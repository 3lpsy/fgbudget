use fgbudget_wire_meta::ApiError;
use sea_orm::{DbErr, SqlErr};

#[derive(Debug, thiserror::Error)]
pub enum QueryError {
    /// The input broke a rule. The message names the rule, never the value.
    #[error("{0}")]
    Invalid(&'static str),
    /// A unique value is already taken, such as a user name.
    #[error("a record with these values already exists")]
    Exists,
    #[error(transparent)]
    Db(DbErr),
}

impl From<DbErr> for QueryError {
    fn from(error: DbErr) -> Self {
        if matches!(error.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) {
            Self::Exists
        } else {
            Self::Db(error)
        }
    }
}

impl From<QueryError> for ApiError {
    fn from(error: QueryError) -> Self {
        match error {
            QueryError::Invalid(message) => Self::invalid(message),
            QueryError::Exists => Self::conflict("A record with these values already exists"),
            QueryError::Db(error) => error.into(),
        }
    }
}
