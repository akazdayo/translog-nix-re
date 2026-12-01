use crate::log;

use super::narinfo_path::NarInfoPath;

use axum::{
    Router,
    http::{StatusCode, header::CONTENT_TYPE},
    response::IntoResponse,
    routing::get,
};

pub(crate) fn router() -> Router {
    Router::new()
        .route("/nix-cache-info", get(nix_cache_info))
        .route("/{narinfo_path}", get(narinfo))
}

async fn nix_cache_info() -> &'static str {
    "StoreDir: /nix/store\nWantMassQuery: 0\n"
}

async fn narinfo(NarInfoPath(hash): NarInfoPath) -> Result<impl IntoResponse, StatusCode> {
    let narinfo = log::find_narinfo(&hash)
        .await
        .map_err(|error| {
            eprintln!("read transparency log: {error:#}");
            StatusCode::INTERNAL_SERVER_ERROR
        })?
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(([(CONTENT_TYPE, "text/x-nix-narinfo")], narinfo))
}
