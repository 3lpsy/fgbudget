use sea_orm::DbErr;

/// Why a conversation could not be read or changed. No variant carries what it says.
#[derive(Debug, thiserror::Error)]
pub enum ConversationError {
    #[error("{0}")]
    Invalid(&'static str),
    /// The conversation holds as many turns as it may.
    #[error("this conversation holds {0} turns, the most it may: start a new one")]
    Full(u32),
    #[error(transparent)]
    Db(#[from] DbErr),
}
