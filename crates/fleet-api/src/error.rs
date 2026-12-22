use axum::{
    Json,
    extract::rejection::{JsonRejection, PathRejection, QueryRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use fleet_application::ApplicationError;
use fleet_domain::DomainError;
use serde::Serialize;

/// Uniform error body: `{"error": {"code": "...", "message": "..."}}`.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

#[derive(Serialize)]
struct ErrorEnvelope<'a> {
    error: ErrorBody<'a>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    code: &'a str,
    message: &'a str,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorEnvelope {
            error: ErrorBody {
                code: self.code,
                message: &self.message,
            },
        };
        (self.status, Json(body)).into_response()
    }
}

impl From<ApplicationError> for ApiError {
    fn from(error: ApplicationError) -> Self {
        let message = error.to_string();
        match error {
            ApplicationError::DroneNotFound(_) => {
                Self::new(StatusCode::NOT_FOUND, "drone_not_found", message)
            }
            ApplicationError::ConcurrentModification => {
                Self::new(StatusCode::CONFLICT, "concurrent_modification", message)
            }
            ApplicationError::Internal(_) => {
                tracing::error!(%message, "internal error");
                Self::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "an internal error occurred",
                )
            }
            ApplicationError::Domain(domain) => {
                let (status, code) = match domain {
                    DomainError::AlreadyReserved(_) => {
                        (StatusCode::CONFLICT, "drone_already_reserved")
                    }
                    DomainError::NotInService(_) => (StatusCode::CONFLICT, "drone_not_in_service"),
                    DomainError::HasActiveReservation(_) => {
                        (StatusCode::CONFLICT, "drone_has_reservation")
                    }
                    DomainError::InvalidCoordinates => {
                        (StatusCode::UNPROCESSABLE_ENTITY, "invalid_coordinates")
                    }
                    DomainError::InvalidCallsign { .. }
                    | DomainError::InvalidPayload { .. }
                    | DomainError::InvalidRange { .. } => {
                        (StatusCode::UNPROCESSABLE_ENTITY, "invalid_drone")
                    }
                };
                Self::new(status, code, message)
            }
        }
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        Self::new(rejection.status(), "invalid_request", rejection.body_text())
    }
}

impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        Self::new(rejection.status(), "invalid_request", rejection.body_text())
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::new(rejection.status(), "invalid_request", rejection.body_text())
    }
}
