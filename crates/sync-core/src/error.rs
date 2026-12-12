use fgbudget_actual_file::BudgetFileError;
use fgbudget_hlc::{ClockError, InvalidTimestamp};
use fgbudget_sync_proto::DecodeError;
use fgbudget_sync_values::ValueError;
use sea_orm::DbErr;
use thiserror::Error;

/// Why a sync operation on a budget failed. No variant carries a cell value.
#[derive(Debug, Error)]
pub enum SyncError {
    #[error("budget database: {0}")]
    Db(#[from] DbErr),
    #[error(transparent)]
    BudgetFile(#[from] BudgetFileError),
    #[error("budget file: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Timestamp(#[from] InvalidTimestamp),
    #[error(transparent)]
    Decode(#[from] DecodeError),
    /// The server cannot read an end-to-end encrypted message, so it cannot apply one.
    #[error("the message is end-to-end encrypted")]
    Encrypted,
    #[error("a value could not be encoded: {0}")]
    Value(ValueKind),
    /// `send` refused: the stored clock is too far ahead of wall time.
    #[error(transparent)]
    Clock(#[from] ClockError),
    #[error("the budget has no stored clock")]
    NoClock,
    #[error("`{0}` is not a table sync may write")]
    UnknownTable(String),
    #[error("`{table}` has no column `{column}` sync may write")]
    UnknownColumn { table: String, column: String },
    #[error("a row of `{0}` with this id already exists")]
    RowExists(String),
    #[error("no row of `{0}` has this id")]
    RowMissing(String),
    /// An id or key is empty, or an insert or update names no column.
    #[error("a change is empty")]
    EmptyChange,
    /// A local change the database refused, such as a NOT NULL column left unset.
    #[error("the budget database refused a local change: {0}")]
    Refused(DbErr),
    #[error("{0} logged messages are not applied to the live copy")]
    LogNotApplied(usize),
}

/// Which rule a value broke; the value itself is budget data and stays out of the error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ValueKind {
    #[error("the number is not finite")]
    NonFinite,
    #[error("the number has no decimal form")]
    Unformattable,
    #[error("the value has an unknown type tag")]
    Unknown,
}

impl From<ValueError> for SyncError {
    fn from(error: ValueError) -> Self {
        Self::Value(match error {
            ValueError::NonFinite => ValueKind::NonFinite,
            ValueError::Unformattable => ValueKind::Unformattable,
            ValueError::InvalidTypeKey(_) => ValueKind::Unknown,
        })
    }
}
