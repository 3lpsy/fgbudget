use std::fmt;

/// Why a backend call failed, as the API's error codes sort it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// Nobody is signed in (401).
    Unauthenticated,
    /// Signed in, but this credential may not do that (403).
    Forbidden,
    /// The thing is gone (404).
    NotFound,
    /// The request cannot be used; the message says why (400).
    Invalid(String),
    /// One named part of the request cannot be used; the message says why (400). Only a call
    /// that asks for the part gets this; every other refusal is `Invalid`.
    InvalidField { field: String, message: String },
    /// The request loses to the current state (409).
    Conflict(String),
    /// The server has this optional feature switched off (409 `feature-disabled`).
    FeatureDisabled,
    /// The server could not be reached or is not ready.
    Unavailable(String),
}

impl BackendError {
    pub fn is_not_found(&self) -> bool {
        *self == Self::NotFound
    }

    pub fn is_feature_disabled(&self) -> bool {
        *self == Self::FeatureDisabled
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthenticated => f.write_str("Signed out"),
            Self::Forbidden => f.write_str("This sign-in is not allowed to do that"),
            Self::NotFound => {
                f.write_str("That is no longer there. It may have been changed somewhere else")
            }
            Self::FeatureDisabled => f.write_str("That is switched off on this server"),
            Self::Invalid(message)
            | Self::InvalidField { message, .. }
            | Self::Conflict(message)
            | Self::Unavailable(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for BackendError {}
