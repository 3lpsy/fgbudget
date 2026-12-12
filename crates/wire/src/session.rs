use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::validate::validate_name;

/// A person, by the name to show for them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserData {
    pub id: String,
    pub display_name: String,
}

/// A budget by id and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetRefData {
    pub id: String,
    pub name: String,
}

/// A budget file the actor may open. `is_default` marks the one a request without `budget=`
/// addresses, if there is one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetData {
    pub id: String,
    pub name: String,
    pub owner: UserData,
    pub is_default: bool,
    /// Whether the actor may manage the budget's bank connections: its owner or an admin.
    pub can_manage: bool,
}

impl ResponsableData for BudgetData {}

/// The server-wide role of a user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerRole {
    Admin,
    Basic,
}

/// Who is asking and what they may open. `budget` is the default one, `null` when a request
/// has to name its budget (or there is none yet).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionData {
    pub user: UserData,
    pub role: ServerRole,
    pub budget: Option<BudgetRefData>,
    pub budgets: Vec<BudgetData>,
    /// False for a read-only API key: the UI hides what it cannot do.
    pub can_write: bool,
    /// Minting and revoking personal API keys requires a first-party session.
    #[serde(default)]
    pub can_manage_api_keys: bool,
}

impl ResponsableData for SessionData {}

/// Where the browser goes to sign in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInData {
    pub authorization_url: String,
}

impl ResponsableData for SignInData {}

/// A new, empty budget, owned by whoever asks for it.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetStoreData {
    #[validate(custom(function = "validate_name"))]
    pub name: String,
}
