#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValueError {
    /// Upstream's message, which repeats the value. Keep it out of logs: it is budget data.
    #[error("Invalid type key for value: {0}")]
    InvalidTypeKey(String),
    /// NaN and the infinities are never written; no column holds them.
    #[error("a number that is not finite has no encoding")]
    NonFinite,
    /// The formatter met digits it does not understand. Nothing is guessed.
    #[error("the number could not be formatted")]
    Unformattable,
}
