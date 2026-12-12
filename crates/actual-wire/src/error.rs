use serde::{Deserialize, Serialize};

/// The body upstream sends with a failed request: `status` is always `error`. `details` is
/// present only where upstream sends one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorReply {
    pub status: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
}

impl ErrorReply {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            status: "error".to_owned(),
            reason: reason.into(),
            details: None,
        }
    }

    /// What upstream answers with a 500, whatever went wrong.
    pub fn internal() -> Self {
        Self::new("internal-error")
    }
}
