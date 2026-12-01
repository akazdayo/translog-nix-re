use crate::store_path_hash::StorePathHash;

use axum::{
    extract::{FromRequestParts, Path},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Response},
};

// StorePathHashにAxumから直接変換するためのラッパ実装
// StorePathHashと同じでよくね？と思ったが、ここでしか使わない事情を
// グローバルに持ち込む方が違う気がしたので。
pub(super) struct NarInfoPath(pub(super) StorePathHash);

impl<S: Send + Sync> FromRequestParts<S> for NarInfoPath {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Path(path) = Path::<String>::from_request_parts(parts, state)
            .await
            .map_err(IntoResponse::into_response)?;
        let raw_hash = path
            .strip_suffix(".narinfo")
            .ok_or_else(|| StatusCode::NOT_FOUND.into_response())?;

        raw_hash
            .parse()
            .map(Self)
            .map_err(|_| StatusCode::NOT_FOUND.into_response())
    }
}
