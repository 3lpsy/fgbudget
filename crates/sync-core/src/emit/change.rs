use fgbudget_sync_values::Value;

/// A change the server makes to a budget, in table terms. Booleans are `1`/`0`, dates
/// integers `YYYYMMDD`, JSON its text, as in every message.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A new row: one message per column, in the order given. The row must not exist.
    Insert {
        table: String,
        id: String,
        columns: Vec<(String, Value)>,
    },
    /// New values for columns of an existing row.
    Update {
        table: String,
        id: String,
        columns: Vec<(String, Value)>,
    },
    /// Upstream's delete: `tombstone` = 1. The row stays.
    Tombstone { table: String, id: String },
    /// A `metadata.json` key that syncs. Clients send only `budgetName` this way.
    SetPref { key: String, value: Value },
}
