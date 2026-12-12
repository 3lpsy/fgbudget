use axum::http::StatusCode;
use fgbudget_utils::error_chain;
use fgbudget_wire_meta::ApiError;

use crate::ActualError;

/// Why a request was not let through to its handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// No credential, an unknown one, a revoked key or a disabled user: all one answer.
    Unknown,
    /// The session exists and is past its end.
    Expired,
    TooManyFailures,
    /// A read-only API key on a route that writes.
    ReadOnly,
    /// A request that rode on the session cookie and did not come from the web UI's own page.
    CrossSite,
    BodyTooLarge,
    Internal,
}

impl Refusal {
    /// Logs the cause here, where it is known; the client learns only that it was internal.
    pub(crate) fn internal(error: &(dyn std::error::Error + 'static)) -> Self {
        tracing::error!(error = %error_chain(error), "authentication failed internally");
        Self::Internal
    }

    /// The refusal as an Actual client reads it. Upstream's own bodies where it has one: a
    /// client drops its token on `token-not-found` and asks to sign in again on `token-expired`.
    pub fn into_actual(self) -> ActualError {
        let (status, reason, details) = match self {
            Self::Unknown => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                Some("token-not-found"),
            ),
            Self::Expired => (StatusCode::UNAUTHORIZED, "token-expired", None),
            Self::TooManyFailures => (StatusCode::TOO_MANY_REQUESTS, "too-many-requests", None),
            Self::ReadOnly => (
                StatusCode::FORBIDDEN,
                "forbidden",
                Some("api-key-read-only"),
            ),
            // Never reached: no Actual route reads the cookie.
            Self::CrossSite => (StatusCode::FORBIDDEN, "forbidden", None),
            Self::BodyTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "payload-too-large", None),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal-error", None),
        };
        let error = ActualError::new(status, reason);
        match details {
            Some(details) => error.with_details(details),
            None => error,
        }
    }

    /// The refusal in fgbudget's own error envelope.
    pub fn into_api(self) -> ApiError {
        match self {
            Self::Unknown => ApiError::unauthenticated("Authentication required"),
            Self::Expired => ApiError::unauthenticated("The session has expired"),
            Self::TooManyFailures => ApiError::rate_limited(
                "Too many failed API key attempts from this address; try again in a minute",
            ),
            Self::ReadOnly => ApiError::unauthorized("This API key is read-only"),
            Self::CrossSite => {
                ApiError::unauthorized("This request did not come from the fgbudget web page")
            }
            Self::BodyTooLarge => ApiError::invalid("The request body is too large"),
            Self::Internal => ApiError::panic("Internal server error"),
        }
    }
}
