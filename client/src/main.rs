mod checkpoints;

use std::{io, path::PathBuf};

use anyhow::{Context, Result};
use clap::{ArgGroup, Parser};
use futures_util::TryStreamExt;
use tokio::fs::File;
use tokio_util::io::StreamReader;

#[derive(Parser)]
#[command(group(ArgGroup::new("source").required(true).args(["url", "file"])))]
struct Cli {
    /// Full HTTP(S) URL of the checkpoint, including /checkpoint
    #[arg(long)]
    url: Option<reqwest::Url>,

    /// Path to a local checkpoint file
    #[arg(long)]
    file: Option<PathBuf>,

    /// Trusted Go note public key in name+key-id+base64 format
    #[arg(long)]
    public_key: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = Cli::parse();
    let raw = if let Some(url) = args.url {
        let response = reqwest::get(url)
            .await
            .and_then(reqwest::Response::error_for_status)
            .context("fetch checkpoint")?;
        let body = response.bytes_stream().map_err(io::Error::other);
        checkpoints::read_checkpoint(StreamReader::new(body)).await?
    } else {
        let path = args.file.expect("clap requires a checkpoint source");
        let file = File::open(&path)
            .await
            .with_context(|| format!("open {}", path.display()))?;
        checkpoints::read_checkpoint(file)
            .await
            .with_context(|| format!("read checkpoint from {}", path.display()))?
    };

    let checkpoint = checkpoints::verify_checkpoint(&raw, &args.public_key)?;
    println!("origin: {}", checkpoint.origin());
    println!("size: {}", checkpoint.size());
    println!("root hash: {}", checkpoint.hash());
    Ok(())
}
