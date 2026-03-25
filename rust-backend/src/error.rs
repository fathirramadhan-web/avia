

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
    #[error("tidak ditemukan: {0}")]
    NotFound(String),
    #[error("tidak terkonfigurasi: {0}")]
    NotConfigured(String),
    #[error("database: {0}")]
    Db(#[from] sqlx::Error),
    #[error("upstream gagal: {0}")]
    Upstream(String),
    #[error("unauthorized")]
    Unauthorized,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            AppError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            AppError::NotConfigured(_) => (StatusCode::UNPROCESSABLE_ENTITY, "not_configured"),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            AppError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "db_error"),
            AppError::Upstream(_) => (StatusCode::BAD_GATEWAY, "upstream_error"),
            AppError::Message(_) => (StatusCode::BAD_REQUEST, "bad_request"),
        };
        let body = json!({ "ok": false, "error": code, "message": self.to_string() });
        (status, axum::Json(body)).into_response()
    }
}

pub type AppResult<T> = Result<T, AppError>;
