use fgbudget_sync_core::Change;

use crate::base::{ChangeError, ensure_name, text};

/// The budget's name as every client shows it. Rows: none; the one `prefs` message clients
/// send, `budgetName`, which the server mirrors into `metadata.json`.
pub fn set_budget_name(name: &str) -> Result<Vec<Change>, ChangeError> {
    ensure_name(name)?;
    Ok(vec![Change::SetPref {
        key: "budgetName".to_owned(),
        value: text(name),
    }])
}
