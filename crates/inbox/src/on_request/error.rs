use std::time::Duration;

use crate::InboxError;

/// Why a request for suggestions was not taken up at all.
#[derive(Debug, thiserror::Error)]
pub enum AskError {
    /// No model is configured: 409 `feature-disabled` for a client.
    #[error("no model suggests categories on this server")]
    Disabled,
    /// Another request of the same budget held the model for the whole wait.
    #[error("another suggestion for this budget is still being asked for")]
    Busy,
    /// The budget's minute of questions is used up; room for these opens after the wait.
    #[error("too many suggestions were asked for this minute")]
    RateLimited(Duration),
    #[error(transparent)]
    Inbox(#[from] InboxError),
}

/// Why one transaction of a request got no answer. The others are answered all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unanswered {
    NotFound,
    /// The row has no category of its own to suggest; the words say why.
    NotApplicable(&'static str),
    /// The model did not answer: a timeout, no connection or an error status.
    Unavailable {
        is_timeout: bool,
    },
    /// It answered, and no reply could be used: cut short, or not the requested JSON.
    Unusable,
}
