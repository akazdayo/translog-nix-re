mod checkpoints;
mod proxy;
mod store_path_hash;

use anyhow::{Context, Result};
use tokio::net::TcpListener;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let address = "127.0.0.1:12345";
    let listener = TcpListener::bind(address)
        .await
        .with_context(|| format!("bind proxy on {address}"))?;
    println!("Listening on http://{address}");
    axum::serve(listener, proxy::router()).await?;
    Ok(())
}
