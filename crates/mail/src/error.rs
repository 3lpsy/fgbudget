use fgbudget_mail_rules::RuleError;
use sea_orm::DbErr;

/// Why a mail record could not be read or written. Nothing of a message is repeated.
#[derive(Debug, thiserror::Error)]
pub enum MailError {
    #[error(transparent)]
    Db(#[from] DbErr),
    #[error(transparent)]
    Query(#[from] fgbudget_queries::QueryError),
    #[error("{0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Rule(#[from] RuleError),
    /// A stored value this server could not have written.
    #[error("a stored mail record is malformed: {0}")]
    Stored(&'static str),
    #[error("a budget holds at most {0} mail rules")]
    TooManyRules(usize),
}
