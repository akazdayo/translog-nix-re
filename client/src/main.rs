mod checkpoints;

use std::{fs::File, path::PathBuf};

use anyhow::{Context, Result};
use clap::{ArgGroup, Parser};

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

fn main() -> Result<()> {
    let args = Cli::parse();
    let raw = if let Some(url) = args.url {
        let response = reqwest::blocking::get(url)
            .and_then(reqwest::blocking::Response::error_for_status)
            .context("fetch checkpoint")?;
        checkpoints::read_checkpoint(response)?
    } else {
        let path = args.file.expect("clap requires a checkpoint source");
        let file = File::open(&path).with_context(|| format!("open {}", path.display()))?;
        checkpoints::read_checkpoint(file)
            .with_context(|| format!("read checkpoint from {}", path.display()))?
    };

    let checkpoint = checkpoints::verify_checkpoint(&raw, &args.public_key)?;
    println!("origin: {}", checkpoint.origin());
    println!("size: {}", checkpoint.size());
    println!("root hash: {}", checkpoint.hash());
    Ok(())
}
