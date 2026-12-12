use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One thing a feature did to the budget: who or what acted, the stable action code, the id
/// of what it was done to, and ids, kinds and counts. Never what a row says. `at` is Unix
/// seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Activity {
    pub id: i64,
    pub at: i64,
    /// `person`, `api_key`, `assistant`, `mcp`, `mail`, `reference` or `server`.
    pub actor: String,
    /// The display name of the user behind the actor.
    pub user: Option<String>,
    /// A code such as `proposal.applied`.
    pub action: String,
    pub subject: String,
    pub detail: Option<Value>,
}

/// What narrows the activity log: one action code, one user by id.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivityFilter {
    pub action: Option<String>,
    pub user_id: Option<String>,
}
