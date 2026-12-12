use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// One entry of the activity log. `at` is Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityData {
    pub id: i64,
    pub at: i64,
    /// Who did it: `person`, `api_key`, `assistant`, `mcp`, `mail`, `reference` or `server`.
    pub actor: String,
    /// The display name of the user behind it, when there is one.
    pub user: Option<String>,
    /// A stable code: `proposal.applied`.
    pub action: String,
    /// The id of what it was done to.
    pub subject: String,
    /// Ids, kinds and counts. Never what a row says.
    pub detail: Option<serde_json::Value>,
}

impl ResponsableData for ActivityData {}
