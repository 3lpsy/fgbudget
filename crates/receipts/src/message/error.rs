/// Why a raw message was not parsed. It says which bound, never what the message held.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MessageError {
    #[error("the message is empty")]
    Empty,
    #[error("the message is larger than {0} bytes")]
    TooLarge(usize),
    #[error("the message's headers are larger than {0} bytes")]
    HeadersTooLarge(usize),
    #[error("the bytes are not an email message")]
    NotAMessage,
    #[error("the message has more than {0} parts")]
    TooManyParts(usize),
    #[error("the message nests deeper than {0} levels")]
    TooDeep(usize),
    #[error("invalid limit: {0}")]
    Limit(&'static str),
}

/// Why a sender policy was refused before any message was judged.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PolicyError {
    #[error("the sender allowlist needs 1 to {0} addresses")]
    AllowlistCount(usize),
    #[error("an allowlist entry is not a plain email address")]
    Address,
    #[error("the authentication service id must be 1 to 255 visible ASCII characters")]
    AuthservId,
}
