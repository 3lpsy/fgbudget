use crate::Transaction;

/// Why an action left the transaction alone where upstream would have changed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipReason {
    /// A Handlebars template. Not evaluated by fgbudget.
    Template,
    /// A spreadsheet formula. Not evaluated by fgbudget.
    Formula,
    /// The value's JSON type does not fit the field, or the field is not a column.
    ValueType,
    /// The target account cannot receive this transfer.
    UnavailableTransfer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// Empty for actions applied by hand, outside a rule.
    pub rule_id: String,
    /// Position in the rule's `actions`.
    pub action: usize,
    pub reason: SkipReason,
}

/// What running rules over one transaction produced. Nothing is stored: the caller persists
/// the transaction, its `subtransactions` and `World::created_payees`.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub transaction: Transaction,
    /// Ids of the rules whose actions ran, in the order they ran.
    pub applied: Vec<String>,
    pub skipped: Vec<Skipped>,
}
