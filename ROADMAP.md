GOAL: サーバーが独立して動作できるように

1. 観測対象を追加可能に DONE
2. 取得したNarInfoをノーマライズする DONE

GOAL: キャッシュプロキシでオフライン的にNarInfoフロントを構築する

- HTTP Binary Cacheとしての実装を追加
- Logsを検証可能 DONE
- Logsからデータ落として、検証する
- NarInfoフロントを作成する
- Nix Flakeを用意してインストール可能に
- 存在しないキャッシュは上流に問い合わせる仕組みを
- 統合テストを追加する demoするときも使えるかもね？

最終的にやりたいこと
Nixのキャッシュサーバーをプロキシして、サーバーから落としてきたLogからNarInfoは取得するようにする。
NARはそのままにしておいて、上流から取得する。
想定する攻撃パターン: 上流が任意のタイミングでNARを変更できる。これによって再現性が失われること
-> そのために、1回で結果を固定してしまおうという策略。tlogを用いることで観測サーバーを比較的信頼せずにも済むのでは!？みたいな

BUGFIX

1. 観測エンドポイントの取得先を許可済みの上流キャッシュに限定し、リダイレクト先にも同じ制限を適用する。
2. `URL` や `NarHash` など、NarInfo の必須項目をログへの追記前に検証し、欠けているレスポンスは記録しない。

```bash
store_path=$(nix eval --raw 'nixpkgs#hello.outPath') &&
curl -i http://127.0.0.1:3000/api/v1/observe \
  -H 'Content-Type: application/json' \
  --data "{\"cache_url\":\"https://cache.nixos.org\",\"store_path\":\"$store_path\"}"

curl -i http://127.0.0.1:12345/vmg6xkpgylls4kmzd2di3w4886c34bwp.narinfo
```
