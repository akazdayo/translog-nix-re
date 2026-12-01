//! Tessera のローカルログを、チェックポイント → bundle → エントリの順にたどる。
//! 索引は作らず、リクエストごとに bundle を1ファイルずつ読み込む。

use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use axum::Json;
use nix_narinfo::NarInfo;
use reqwest::Url;
use serde::Deserialize;
use signed_note::Note;
use tlog_tiles::Checkpoint;
use tokio::fs;

use crate::store_path_hash::StorePathHash;

// プロセスの作業ディレクトリからの相対パス。`client/` から起動する想定。
const LOG_DIR: &str = "../logs";
const BUNDLE_WIDTH: u64 = 256;

// Go サーバーがログに追記する JSON 形式。`narinfo` には複数行のテキストが入る。
#[derive(Deserialize)]
struct LogEntry {
    cache_url: String,
    narinfo: String,
}

/// ログの先頭から探し、同じハッシュが複数あっても最初に記録された NarInfo を返す。
/// 見つからなければ `Ok(None)`、探索中に読み込みやデコードに失敗したら `Err` を返す。
pub(crate) async fn find_narinfo(hash: &StorePathHash) -> Result<Option<String>> {
    // shortcut: 信頼済みのローカルログを毎回走査する。リモート同期時に署名と Merkle root を検証する。
    let dir = Path::new(LOG_DIR);
    let raw = fs::read(dir.join("checkpoint"))
        .await
        .context("read checkpoint")?;
    // ここでは署名付き Note の形式をパースして本文を取り出すだけ。署名の検証は行わない。
    let note = Note::from_bytes(&raw).context("parse checkpoint note")?;
    let checkpoint =
        Checkpoint::from_bytes(note.text()).map_err(|_| anyhow!("invalid checkpoint"))?;
    // チェックポイントの件数で走査範囲を固定する。末尾の bundle のファイル名もこの件数で決まる。
    let size = checkpoint.size();

    // `offset` は bundle の先頭エントリの位置。256 で割ると、0 始まりの bundle 番号になる。
    // たとえば258件なら、`000` に256件、`001.p/2` に残り2件が入る。
    for offset in (0..size).step_by(BUNDLE_WIDTH as usize) {
        let width = (size - offset).min(BUNDLE_WIDTH);
        let path = dir.join(bundle_path(offset / BUNDLE_WIDTH, width));
        let bytes = fs::read(&path)
            .await
            .with_context(|| format!("read {}", path.display()))?;
        if let Some(narinfo) = find_in_bundle(&bytes, width, hash)
            .with_context(|| format!("decode {}", path.display()))?
        {
            return Ok(Some(narinfo));
        }
    }
    Ok(None)
}

// Tessera では bundle 番号を下3桁ずつに分け、上位の桁は `x` 付きのディレクトリにする（例: 1234 → x001/234）。
fn bundle_path(mut index: u64, width: u64) -> String {
    // 末尾の3桁がファイル名。残りを下から3桁ずつ取り出し、パスの先頭に足していく。
    let mut path = format!("{:03}", index % 1000);
    index /= 1000;
    while index > 0 {
        path = format!("x{:03}/{path}", index % 1000);
        index /= 1000;
    }
    // 256件未満の部分 bundle には `.p/<件数>` が付く。
    if width < BUNDLE_WIDTH {
        path.push_str(&format!(".p/{width}"));
    }
    format!("tile/entries/{path}")
}

fn find_in_bundle(mut bytes: &[u8], width: u64, hash: &StorePathHash) -> Result<Option<String>> {
    // bundle は「2バイトのビッグエンディアンの長さ + その長さの JSON」の繰り返し。
    for _ in 0..width {
        let (length, tail) = bytes.split_first_chunk().context("missing entry length")?;
        let (entry, tail) = tail
            .split_at_checked(usize::from(u16::from_be_bytes(*length)))
            .context("truncated log entry")?;
        // `bytes` は未処理の部分を指すスライス。ここで次のエントリの長さフィールドまで進める。
        bytes = tail;
        let Json(entry) = Json::<LogEntry>::from_bytes(entry)?;
        let narinfo: NarInfo = entry.narinfo.parse().context("parse NarInfo")?;
        // リクエストのキーは `<hash>.narinfo` のハッシュ部分なので、StorePath の名前部分は比較しない。
        let basename = narinfo.store_path().to_basename();
        if basename.split_once('-').map(|(digest, _)| digest) != Some(hash.as_str()) {
            continue;
        }

        // Nix が上流から NAR を直接取得できるよう絶対 URL にする。末尾の `/` で上流のサブパスを維持する。
        // たとえば `https://cache.example/subdir/` を基準にすると、`nar/foo.nar` は `/subdir/nar/foo.nar` になる。
        let base = Url::parse(&format!("{}/", entry.cache_url.trim_end_matches('/')))?;
        let url = base.join(narinfo.url())?;
        ensure!(
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none(),
            "NAR URL must be HTTP(S) without credentials"
        );
        return Ok(Some(rewrite_nar_url(&entry.narinfo, &url)));
    }
    // 一致せず最後まで走査した場合は、想定件数を読み終えて余分なデータがないことも確認する。
    ensure!(bytes.is_empty(), "extra bytes in entry bundle");
    Ok(None)
}

fn rewrite_nar_url(original: &str, absolute_url: &Url) -> String {
    // `NarHash` や署名など、URL 以外のフィールドはログに記録されたまま返す。
    let mut response = String::new();
    for line in original.split_inclusive('\n') {
        if line.starts_with("URL:") {
            response.push_str(&format!("URL: {absolute_url}\n"));
        } else {
            response.push_str(line);
        }
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_first_matching_narinfo_with_absolute_url() -> Result<()> {
        let hash = "0123456789abcdfghijklmnpqrsvwxyz";
        let other_hash = "00000000000000000000000000000000";
        let nar_hash = "sha256:0000000000000000000000000000000000000000000000000000";
        let mut bundle = Vec::new();
        // 別のハッシュは飛ばし、同じハッシュの2件目より1件目を優先することを確認する。
        for (hash, nar) in [(other_hash, "other"), (hash, "first"), (hash, "later")] {
            let json = format!(
                r#"{{"cache_url":"https://cache.example/subdir","narinfo":"URL: nar/{nar}.nar\nNarHash: {nar_hash}\nStorePath: /nix/store/{hash}-test\nNarSize: 1\nX-Note:  keep as-is\n"}}"#
            );
            bundle.extend_from_slice(&(json.len() as u16).to_be_bytes());
            bundle.extend_from_slice(json.as_bytes());
        }
        let narinfo = find_in_bundle(&bundle, 3, &hash.parse()?)?;
        assert_eq!(
            narinfo.as_deref(),
            Some(
                format!(
                    "URL: https://cache.example/subdir/nar/first.nar\nNarHash: {nar_hash}\nStorePath: /nix/store/{hash}-test\nNarSize: 1\nX-Note:  keep as-is\n"
                )
                .as_str()
            )
        );
        assert_eq!(bundle_path(1234, 2), "tile/entries/x001/234.p/2");
        assert_eq!(bundle_path(1234, 256), "tile/entries/x001/234");
        Ok(())
    }
}
