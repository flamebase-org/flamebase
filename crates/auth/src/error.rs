use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct FirebaseErrorDetail {
    pub message: String,
    pub domain: &'static str,
    pub reason: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirebaseErrorBody {
    pub code: u16,
    pub message: String,
    pub errors: Vec<FirebaseErrorDetail>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FirebaseErrorPayload {
    pub error: FirebaseErrorBody,
}

#[derive(Debug, Clone)]
pub struct FirebaseError {
    pub status: StatusCode,
    pub message: String,
    pub reason: &'static str,
}

impl FirebaseError {
    pub fn new(status: StatusCode, message: impl Into<String>, reason: &'static str) -> Self {
        Self {
            status,
            message: message.into(),
            reason,
        }
    }

    pub fn invalid_api_key() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_API_KEY", "invalid")
    }

    pub fn invalid_id_token() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_ID_TOKEN", "invalid")
    }

    pub fn token_expired() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "TOKEN_EXPIRED", "invalid")
    }

    pub fn invalid_refresh_token() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_REFRESH_TOKEN", "invalid")
    }

    pub fn missing_refresh_token() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MISSING_REFRESH_TOKEN", "invalid")
    }

    pub fn invalid_grant_type() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_GRANT_TYPE", "invalid")
    }

    pub fn user_not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "USER_NOT_FOUND", "notFound")
    }

    pub fn user_disabled() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "USER_DISABLED", "invalid")
    }

    pub fn email_exists() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "EMAIL_EXISTS", "invalid")
    }

    pub fn email_not_found() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "EMAIL_NOT_FOUND", "invalid")
    }

    pub fn invalid_password() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_PASSWORD", "invalid")
    }

    pub fn invalid_email() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_EMAIL", "invalid")
    }

    pub fn weak_password() -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "WEAK_PASSWORD : Password should be at least 6 characters",
            "invalid",
        )
    }

    pub fn invalid_oob_code() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_OOB_CODE", "invalid")
    }

    pub fn expired_oob_code() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "EXPIRED_OOB_CODE", "invalid")
    }

    pub fn missing_email() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MISSING_EMAIL", "invalid")
    }

    pub fn missing_password() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MISSING_PASSWORD", "invalid")
    }

    pub fn operation_not_allowed() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "OPERATION_NOT_ALLOWED", "invalid")
    }

    pub fn invalid_idp_response(detail: impl Into<String>) -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            format!("INVALID_IDP_RESPONSE : {}", detail.into()),
            "invalid",
        )
    }

    pub fn invalid_phone_number() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_PHONE_NUMBER", "invalid")
    }

    pub fn missing_phone_number() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MISSING_PHONE_NUMBER", "invalid")
    }

    pub fn phone_exists() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "PHONE_EXISTS", "invalid")
    }

    pub fn phone_not_found() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "PHONE_NOT_FOUND", "invalid")
    }

    pub fn invalid_code() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_CODE", "invalid")
    }

    pub fn session_expired() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "SESSION_EXPIRED", "invalid")
    }

    pub fn missing_session_info() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MISSING_SESSION_INFO", "invalid")
    }

    pub fn missing_code() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "MISSING_CODE", "invalid")
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message, "invalid")
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message, "backendError")
    }
}

impl IntoResponse for FirebaseError {
    fn into_response(self) -> Response {
        let code = self.status.as_u16();
        let payload = FirebaseErrorPayload {
            error: FirebaseErrorBody {
                code,
                message: self.message.clone(),
                errors: vec![FirebaseErrorDetail {
                    message: self.message,
                    domain: "global",
                    reason: self.reason,
                }],
            },
        };
        (self.status, Json(payload)).into_response()
    }
}
