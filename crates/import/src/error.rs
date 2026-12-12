use fgbudget_rules::ApplyError;

/// Why a batch cannot be imported. Nothing is planned for any of its rows.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ImportError {
    #[error("row {row}: `date` is required when adding a transaction")]
    DateRequired { row: usize },
    #[error("row {row}: `payeeName` is required when adding a transaction")]
    PayeeNameRequired { row: usize },
    #[error("row {row}: `{date}` is not a date")]
    BadDate { row: usize, date: String },
    #[error(transparent)]
    Rule(#[from] ApplyError),
}
