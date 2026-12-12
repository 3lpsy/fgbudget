/// Why a value was refused before any request was made. No variant repeats a configured value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InputError {
    #[error("the model endpoint is not a URL")]
    NotAUrl,
    #[error("the model endpoint must use https, or http to a loopback address")]
    NotHttps,
    #[error("the model endpoint must not carry credentials, a query or a fragment")]
    EndpointExtras,
    #[error("the API key is empty or holds characters a header cannot carry")]
    ApiKey,
    #[error("the model name must be 1 to 128 visible ASCII characters")]
    Model,
    #[error("invalid setting: {0}")]
    Setting(&'static str),
    #[error("a category list needs 1 to {0} categories")]
    CategoryCount(usize),
    #[error("a category id must be 1 to 64 of A-Z, a-z, 0-9, `-` and `_`, and not `none`")]
    CategoryId,
    #[error("a category id appears twice")]
    DuplicateCategory,
    #[error("a receipt needs 1 to {0} lines")]
    LineCount(usize),
}

/// Why the model gave no usable answer. No variant carries the prompt, the reply or the key.
#[derive(Debug, Clone, thiserror::Error)]
pub enum CategorizerError {
    #[error(transparent)]
    Input(#[from] InputError),
    #[error("the model endpoint answered {0}")]
    Status(u16),
    #[error("the model did not answer in time")]
    Timeout,
    #[error("the model endpoint could not be reached: {0}")]
    Transport(String),
    #[error("the model endpoint's answer was larger than {0} bytes")]
    TooLarge(usize),
    /// The reply was not the JSON the request's schema describes. Says which part, never its text.
    #[error("the model's reply was not usable: {0}")]
    MalformedReply(&'static str),
    /// The reply stopped at the token limit before its answer was whole. `reasoning` says
    /// whether the model had spent tokens on reasoning text, which is never read as an answer.
    #[error("the model ran out of tokens before it answered ({})", reasoning_note(.reasoning))]
    TruncatedReply { reasoning: bool },
}

fn reasoning_note(reasoning: &bool) -> &'static str {
    if *reasoning {
        "it spent them reasoning"
    } else {
        "the reply held no reasoning"
    }
}
