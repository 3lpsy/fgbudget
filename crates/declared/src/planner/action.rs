use std::fmt;

use fgbudget_actual_math::Month;
use fgbudget_orm::declared_row::Kind;
use fgbudget_orm::user::Role;

use crate::{AccountKind, Amount, PersonName};

/// A row of a budget file, by id, with the name it had when the plan was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    pub name: String,
}

/// One step of a plan. A plan is the steps in the order they are applied; an empty plan means
/// the server already matches the declaration.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    CreateUser {
        user_name: PersonName,
        display_name: Option<PersonName>,
        role: Role,
        /// The first admin declared into a server without an owner becomes its owner.
        is_owner: bool,
    },
    CreateBudget {
        name: String,
    },
    RenameBudget {
        name: String,
    },
    /// The owner before keeps access.
    SetOwner {
        user_name: PersonName,
    },
    GrantAccess {
        user_name: PersonName,
    },
    /// The expense groups a new budget file starts with, in a budget nobody has changed yet.
    RemoveDefaultGroups {
        groups: Vec<Row>,
    },
    /// An existing row of the same name becomes the key's row.
    Adopt {
        kind: Kind,
        key: String,
        row: Row,
    },
    CreateAccount {
        key: String,
        id: String,
        name: String,
        kind: AccountKind,
        off_budget: bool,
    },
    RenameAccount {
        key: String,
        id: String,
        name: String,
    },
    /// fgbudget's own note of what the account holds; the budget file is not written.
    SetAccountKind {
        key: String,
        id: String,
        kind: AccountKind,
    },
    SetAccountOffBudget {
        key: String,
        id: String,
        off_budget: bool,
    },
    CreateGroup {
        key: String,
        id: String,
        name: String,
        is_income: bool,
    },
    RenameGroup {
        key: String,
        id: String,
        name: String,
    },
    /// Before `before`, or last among the groups.
    MoveGroup {
        key: String,
        id: String,
        before: Option<String>,
    },
    CreateCategory {
        key: String,
        id: String,
        group: String,
        name: String,
        hidden: bool,
    },
    RenameCategory {
        key: String,
        id: String,
        name: String,
    },
    SetCategoryHidden {
        key: String,
        id: String,
        hidden: bool,
    },
    /// Into `group`, its declared one, last.
    MoveCategory {
        key: String,
        id: String,
        group: String,
    },
    /// Within `group`, where it is: before `before`, or last.
    ReorderCategory {
        key: String,
        id: String,
        group: String,
        before: Option<String>,
    },
    SetAmount {
        key: String,
        id: String,
        month: Month,
        amount: Amount,
    },
}

// What an operator reads in the log and from `declared plan`. Keys and names only: an amount
// is never written, and a person named in the people file is shown as their place there.
impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateUser {
                user_name,
                role,
                is_owner,
                ..
            } => {
                let owner = if *is_owner { ", server owner" } else { "" };
                write!(f, "create user {user_name} ({}{owner})", role.as_str())
            }
            Self::CreateBudget { name } => write!(f, "create budget {name:?}"),
            Self::RenameBudget { name } => write!(f, "rename budget to {name:?}"),
            Self::SetOwner { user_name } => write!(f, "make {user_name} the owner"),
            Self::GrantAccess { user_name } => write!(f, "give {user_name} access"),
            Self::RemoveDefaultGroups { groups } => {
                let names: Vec<&str> = groups.iter().map(|group| group.name.as_str()).collect();
                write!(f, "remove the default groups {names:?}")
            }
            Self::Adopt { kind, key, row } => {
                write!(f, "adopt {} {:?} as {key}", kind.as_str(), row.name)
            }
            Self::CreateAccount {
                key,
                name,
                kind,
                off_budget,
                ..
            } => {
                let budget = if *off_budget {
                    "off budget"
                } else {
                    "on budget"
                };
                let kind = kind.as_str();
                write!(f, "create account {key} {name:?} ({kind}, {budget})")
            }
            Self::RenameAccount { key, name, .. } => write!(f, "rename account {key} to {name:?}"),
            Self::SetAccountKind { key, kind, .. } => {
                write!(f, "make account {key} a {} account", kind.as_str())
            }
            Self::SetAccountOffBudget {
                key, off_budget, ..
            } => {
                let side = if *off_budget { "off" } else { "on" };
                write!(f, "put account {key} {side} budget")
            }
            Self::CreateGroup {
                key,
                name,
                is_income,
                ..
            } => {
                let income = if *is_income { " (income)" } else { "" };
                write!(f, "create group {key} {name:?}{income}")
            }
            Self::RenameGroup { key, name, .. } => write!(f, "rename group {key} to {name:?}"),
            Self::MoveGroup { key, .. } => write!(f, "reorder group {key}"),
            Self::CreateCategory {
                key, name, hidden, ..
            } => {
                let hidden = if *hidden { " (hidden)" } else { "" };
                write!(f, "create category {key} {name:?}{hidden}")
            }
            Self::RenameCategory { key, name, .. } => {
                write!(f, "rename category {key} to {name:?}")
            }
            Self::SetCategoryHidden { key, hidden, .. } => {
                let verb = if *hidden { "hide" } else { "show" };
                write!(f, "{verb} category {key}")
            }
            Self::MoveCategory { key, .. } => {
                write!(f, "move category {key} into its declared group")
            }
            Self::ReorderCategory { key, .. } => write!(f, "reorder category {key}"),
            Self::SetAmount { key, month, .. } => write!(f, "set the {month} amount of {key}"),
        }
    }
}
