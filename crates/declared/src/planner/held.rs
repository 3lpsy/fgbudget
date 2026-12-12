use std::fmt;

use fgbudget_orm::declared_row::Kind;

/// Why a run left a declared row as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// A person deleted the row. It is not made again until its key is restored.
    Removed,
    /// Its declared group has no row in the budget.
    GroupMissing,
    /// Another row holds the declared name where this one would take it.
    NameTaken,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Removed => "removed",
            Self::GroupMissing => "group-missing",
            Self::NameTaken => "name-taken",
        }
    }
}

/// A declared row a run did not apply, by key. Everything else of the budget still applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub kind: Kind,
    pub key: String,
    pub reason: Reason,
}

// Keys only, as in a plan: no name of a row a person made is written.
impl fmt::Display for Held {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = match self.reason {
            Reason::Removed => "deleted in the budget",
            Reason::GroupMissing => "its declared group is not in the budget",
            Reason::NameTaken => "another row holds its declared name",
        };
        write!(f, "{} {} ({why})", self.kind.as_str(), self.key)
    }
}
