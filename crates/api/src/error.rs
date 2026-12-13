use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("introuvable")]
    NotFound,
    #[error("{0}")]
    Unauthorized(String),
    #[error("accès refusé")]
    Forbidden,
    #[error("{0}")]
    Conflict(String),
    #[error("réponses incomplètes ou invalides")]
    Invalid(Vec<studio_core::forms::AnswerError>),
    #[error("{0}")]
    BadRequest(String),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            ApiError::NotFound => StatusCode::NOT_FOUND,
            ApiError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ApiError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            ApiError::Forbidden => StatusCode::FORBIDDEN,
            ApiError::Conflict(_) => StatusCode::CONFLICT,
            ApiError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ApiError::Db(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                StatusCode::CONFLICT
            }
            ApiError::Db(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!(error = %self, "erreur interne");
        }
        let msg = if status == StatusCode::INTERNAL_SERVER_ERROR {
            "erreur interne".to_string()
        } else {
            self.to_string()
        };
        let details = match &self {
            ApiError::Invalid(errs) => json!(errs),
            _ => serde_json::Value::Null,
        };
        (status, Json(json!({ "error": msg, "details": details }))).into_response()
    }
}

pub type ApiResult<T> = Result<T, ApiError>;
