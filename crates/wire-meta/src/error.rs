use std::fmt;

use fgbudget_utils::constants::{
    VALIDATION_BUDGET_REQUIRED_CODE, VALIDATION_BUSY_CODE, VALIDATION_CONFLICT_CODE,
    VALIDATION_DATA_FIELD, VALIDATION_EXISTS_CODE, VALIDATION_FEATURE_DISABLED_CODE,
    VALIDATION_ID_FIELD, VALIDATION_INVALID_CODE, VALIDATION_MODEL_UNAVAILABLE_CODE,
    VALIDATION_MODEL_UNUSABLE_CODE, VALIDATION_PANIC_CODE, VALIDATION_PARSING_CODE,
    VALIDATION_RATE_LIMITED_CODE, VALIDATION_REQUEST_FIELD, VALIDATION_UNAUTHENTICATED_CODE,
    VALIDATION_UNAUTHORIZED_CODE, VALIDATION_UNAVAILABLE_CODE,
};
use fgbudget_utils::status_for_code;
use validator::{ValidationError, ValidationErrors, ValidationErrorsKind};

/// The one API error: a `ValidationErrors` bag whose HTTP status derives from its codes.
#[derive(Debug, Clone)]
pub struct ApiError(pub ValidationErrors);

impl ApiError {
    pub fn new(field: &'static str, code: &'static str, message: impl Into<String>) -> Self {
        let mut errors = ValidationErrors::new();
        errors.add(
            field,
            ValidationError::new(code).with_message(message.into().into()),
        );
        Self(errors)
    }

    /// A path id that parsed but is out of range.
    pub fn invalid_id(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_ID_FIELD, VALIDATION_INVALID_CODE, message)
    }

    /// A path id that is not an integer.
    pub fn unparsable_id(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_ID_FIELD, VALIDATION_PARSING_CODE, message)
    }

    /// Input that could not be parsed into its wire type.
    pub fn parsing(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_DATA_FIELD, VALIDATION_PARSING_CODE, message)
    }

    /// Well-formed input that cannot be used.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_REQUEST_FIELD, VALIDATION_INVALID_CODE, message)
    }

    /// The resource does not exist (404).
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_ID_FIELD, VALIDATION_EXISTS_CODE, message)
    }

    /// Nobody could be identified (401).
    pub fn unauthenticated(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_UNAUTHENTICATED_CODE,
            message,
        )
    }

    /// Identified but refused (403).
    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_UNAUTHORIZED_CODE,
            message,
        )
    }

    /// The request loses to the current state (409).
    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_REQUEST_FIELD, VALIDATION_CONFLICT_CODE, message)
    }

    /// The request must say which budget it means: the actor may open several (409).
    pub fn budget_required(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_BUDGET_REQUIRED_CODE,
            message,
        )
    }

    /// The request acts on an optional feature this server has switched off (409).
    pub fn feature_disabled(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_FEATURE_DISABLED_CODE,
            message,
        )
    }

    /// Too many requests of this kind arrived; the same one may pass later (429).
    pub fn rate_limited(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_RATE_LIMITED_CODE,
            message,
        )
    }

    /// Another request of this kind is still being answered; the same one may pass soon (429).
    pub fn busy(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_REQUEST_FIELD, VALIDATION_BUSY_CODE, message)
    }

    /// The model this request asks did not answer (503).
    pub fn model_unavailable(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_MODEL_UNAVAILABLE_CODE,
            message,
        )
    }

    /// The model answered and its reply could not be used (502).
    pub fn model_unusable(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_MODEL_UNUSABLE_CODE,
            message,
        )
    }

    /// Something this request needs is not ready, such as the OpenID provider (503).
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(
            VALIDATION_REQUEST_FIELD,
            VALIDATION_UNAVAILABLE_CODE,
            message,
        )
    }

    /// An unexpected internal failure (500). The message must not carry internals.
    pub fn panic(message: impl Into<String>) -> Self {
        Self::new(VALIDATION_REQUEST_FIELD, VALIDATION_PANIC_CODE, message)
    }

    /// The status of the first code that names one. Validator's own codes carry none: 400.
    pub fn status(&self) -> u16 {
        first_status(&self.0).unwrap_or(400)
    }

    /// The first error by field name: its field, code and message. The same errors always
    /// give the same one, for a transport that has room for only one.
    pub fn first(&self) -> Option<(String, String, Option<String>)> {
        first_error(&self.0)
    }
}

fn first_error(errors: &ValidationErrors) -> Option<(String, String, Option<String>)> {
    let mut fields: Vec<_> = errors.errors().iter().collect();
    fields.sort_by_key(|(left, _)| *left);
    fields.into_iter().find_map(|(field, kind)| match kind {
        ValidationErrorsKind::Field(list) => list.first().map(|error| {
            let message = error.message.as_ref().map(ToString::to_string);
            (field.to_string(), error.code.to_string(), message)
        }),
        ValidationErrorsKind::Struct(nested) => first_error(nested),
        ValidationErrorsKind::List(items) => items.values().find_map(|item| first_error(item)),
    })
}

fn first_status(errors: &ValidationErrors) -> Option<u16> {
    errors.errors().values().find_map(|kind| match kind {
        ValidationErrorsKind::Field(fields) => {
            fields.iter().find_map(|error| status_for_code(&error.code))
        }
        ValidationErrorsKind::Struct(nested) => first_status(nested),
        ValidationErrorsKind::List(items) => items.values().find_map(|item| first_status(item)),
    })
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for ApiError {}

impl From<ValidationErrors> for ApiError {
    fn from(errors: ValidationErrors) -> Self {
        Self(errors)
    }
}
