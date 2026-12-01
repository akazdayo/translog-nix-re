use super::narinfo_path::NarInfoPath;

use axum::{Router, http::StatusCode, routing::get};

pub(crate) fn router() -> Router {
    Router::new()
        .route("/nix-cache-info", get(nix_cache_info))
        .route("/{narinfo_path}", get(narinfo))
}

async fn nix_cache_info() -> &'static str {
    "StoreDir: /nix/store\nWantMassQuery: 0\n"
}

async fn narinfo(NarInfoPath(_hash): NarInfoPath) -> StatusCode {
    // TODO: 検証済みログから hash を引き、NAR の URL を絶対 URL にして返す。
    StatusCode::NOT_IMPLEMENTED
}
