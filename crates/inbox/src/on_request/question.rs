use fgbudget_actual_queries::Date;

/// One transaction a person asks a suggestion for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// A transaction of the budget, by its id.
    Saved(String),
    /// One that is not saved yet. Its values are the caller's to check.
    Draft(Draft),
}

/// A transaction as a form holds it before it is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub payee: String,
    pub amount: i64,
    pub date: Date,
    /// The account's name, as a model is told it.
    pub account: String,
    pub notes: Option<String>,
}

/// What the model proposes for one transaction. Nothing of it is applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    /// None when the model answered and named no category this row may take.
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    /// The API's `confidence`: `high` when true. Never true without a category.
    pub is_sure: bool,
    pub confidence: u8,
    /// The model's one line, or why there is no category.
    pub reason: String,
}
