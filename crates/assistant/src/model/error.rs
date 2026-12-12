use fgbudget_categorizer::CategorizerError;

/// Why the model gave no reply a turn can use. No variant carries the prompt, the reply or
/// the key.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    /// It did not answer: down, slow, or refusing for now.
    #[error("the model did not answer: {0}")]
    Unavailable(String),
    /// It answered with something that is not a usable reply.
    #[error("the model's reply was not usable: {0}")]
    Unusable(String),
}

impl From<CategorizerError> for ModelError {
    fn from(error: CategorizerError) -> Self {
        let words = error.to_string();
        match error {
            CategorizerError::Timeout | CategorizerError::Transport(_) => Self::Unavailable(words),
            // A request the endpoint refuses as malformed comes back the same every time.
            CategorizerError::Status(code) if (400..500).contains(&code) && code != 429 => {
                Self::Unusable(words)
            }
            CategorizerError::Status(_) => Self::Unavailable(words),
            _ => Self::Unusable(words),
        }
    }
}
