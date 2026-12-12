use serde::{Deserialize, Serialize};

use super::Id;

/// What a person may do with the budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Owner,
    Member,
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Self::Owner => "Owner",
            Self::Member => "Member",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: Id,
    pub display_name: String,
}

impl User {
    /// The letter an avatar shows.
    pub fn initial(&self) -> String {
        self.display_name
            .chars()
            .next()
            .map(|letter| letter.to_uppercase().collect())
            .unwrap_or_else(|| "?".to_owned())
    }
}

/// A budget the person may open. Every data call reads and writes the open one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetRef {
    pub id: Id,
    pub name: String,
    /// Whether the person may manage the budget's bank connections: its owner or an admin.
    /// A server that does not say is taken to mean no.
    #[serde(default)]
    pub can_manage: bool,
}

/// What a person may do with the server itself. Only an admin reads its log.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerRole {
    Admin,
    #[default]
    Basic,
}

/// Who is signed in and which budget is open: `None` for someone who has no budget yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub user: User,
    /// A server that does not say is taken to mean the lesser role.
    #[serde(default)]
    pub role: ServerRole,
    pub budget: Option<BudgetRef>,
    /// Every budget the person may open; a backend that lists them elsewhere leaves it empty.
    #[serde(default)]
    pub budgets: Vec<BudgetRef>,
    /// False for a credential that may only read; the UI then offers no change.
    pub can_write: bool,
    /// Minting and revoking personal API keys requires a first-party session.
    #[serde(default)]
    pub can_manage_api_keys: bool,
}

impl Session {
    pub fn is_admin(&self) -> bool {
        self.role == ServerRole::Admin
    }

    /// Whether the open budget's bank connections are this person's to manage.
    pub fn is_manager(&self) -> bool {
        self.budget.as_ref().is_some_and(|budget| budget.can_manage)
    }
}

/// Where the browser goes to sign in with the OpenID provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignIn {
    pub authorization_url: String,
}

/// A new, empty budget.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetInput {
    pub name: String,
}
