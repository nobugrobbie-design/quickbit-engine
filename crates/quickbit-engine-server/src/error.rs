//! HTTP error type.

use actix_web::http::StatusCode;
use actix_web::{HttpResponse, ResponseError};
use serde_json::json;

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "missing or invalid API key")
    }

    pub fn forbidden() -> Self {
        Self::new(StatusCode::FORBIDDEN, "origin is not allowed")
    }

    pub fn service_unavailable() -> Self {
        Self::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "credential service is temporarily unavailable",
        )
    }

    pub fn upstream_rate_limited() -> Self {
        Self::new(
            StatusCode::TOO_MANY_REQUESTS,
            "credential service rate limit exceeded",
        )
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        self.status
    }

    fn error_response(&self) -> HttpResponse {
        HttpResponse::build(self.status).json(json!({ "error": self.message }))
    }
}

impl From<quickbit_engine::EngineError> for ApiError {
    fn from(error: quickbit_engine::EngineError) -> Self {
        Self::internal(error.to_string())
    }
}

impl From<quickbit_engine::StoreError> for ApiError {
    fn from(error: quickbit_engine::StoreError) -> Self {
        Self::internal(error.to_string())
    }
}
