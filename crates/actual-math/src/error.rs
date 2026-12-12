use crate::Month;

/// A computed figure, named in `MathError::OutOfRange`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    Balance,
    GroupReceived,
    GroupBudgeted,
    GroupSpent,
    GroupBalance,
    FromLastMonth,
    IncomeAvailable,
    LastMonthOverspent,
    TotalBudgeted,
    AutoHold,
    ToBudget,
    TotalSpent,
    TotalBalance,
}

/// Why the figures could not be computed. Input errors name the offending row.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MathError {
    #[error("first month {first} is after last month {last}")]
    EmptyRange { first: Month, last: Month },
    /// The client takes total income from the first income group and cannot build a month without one.
    #[error("no income group")]
    NoIncomeGroup,
    #[error("group {id} is listed twice")]
    DuplicateGroup { id: String },
    #[error("category {id} is listed twice")]
    DuplicateCategory { id: String },
    /// An income category in an expense group or the reverse; no client writes that.
    #[error("category {id} and its group disagree on is_income")]
    KindMismatch { id: String },
    #[error("two budget rows for category {category} in {month}")]
    DuplicateBudgetRow { month: Month, category: String },
    #[error("two transaction sums for category {category} in {month}")]
    DuplicateSumRow { month: Month, category: String },
    #[error("two hold rows for {month}")]
    DuplicateHoldRow { month: Month },
    /// The client refuses arithmetic past `MAX_AMOUNT` in either direction; so does this crate.
    #[error("{figure:?} of {month} is outside the range the client computes")]
    OutOfRange { month: Month, figure: Figure },
}
