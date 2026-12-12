use fgbudget_categorizer::CategorizerError;

/// Why the model gave no reading. Nothing of the message or the reply is repeated.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ReadError {
    #[error("invalid setting: {0}")]
    Setting(&'static str),
    #[error("the message has no text to read")]
    NoText,
    #[error(transparent)]
    Model(#[from] CategorizerError),
    #[error("the model's reply was refused: {0}")]
    Reply(&'static str),
}

impl ReadError {
    /// The model was out of reach, busy or refused the endpoint's key or route: the same
    /// message may read well once the endpoint does. A 400 is about the request.
    pub fn is_outage(&self) -> bool {
        match self {
            Self::Model(CategorizerError::Timeout | CategorizerError::Transport(_)) => true,
            Self::Model(CategorizerError::Status(status)) => {
                matches!(*status, 401 | 403 | 404 | 429) || *status >= 500
            }
            _ => false,
        }
    }

    /// The model answered, and not in the shape asked for.
    pub(crate) fn is_bad_reply(&self) -> bool {
        matches!(
            self,
            Self::Reply(_)
                | Self::Model(
                    CategorizerError::MalformedReply(_) | CategorizerError::TruncatedReply { .. }
                )
        )
    }
}
