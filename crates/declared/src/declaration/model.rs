use std::fmt;

use fgbudget_orm::user::Role;
use serde::Deserialize;

use super::person::PersonName;

/// One budget: its declaration file, with the people that file left to the people file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// Names the budget for good: the file id is derived from it.
    pub key: String,
    pub name: String,
    /// The user name of the budget's owner.
    pub owner: PersonName,
    /// User names the budget is shared with.
    pub members: Vec<PersonName>,
    /// Overwrite a current-month amount a person changed. Off: only a zero or unset one is set.
    pub enforce_amounts: bool,
    /// Users created when absent. An existing user is never changed.
    pub users: Vec<DeclaredUser>,
    pub accounts: Vec<DeclaredAccount>,
    pub category_groups: Vec<DeclaredGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredUser {
    /// The identity the OpenID provider reports: what a sign-in is matched by.
    pub user_name: PersonName,
    pub display_name: Option<PersonName>,
    pub role: Role,
}

/// What an account holds, in the words of fgbudget's API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Checking,
    Savings,
    Credit,
    Investment,
    Loan,
    Cash,
}

impl AccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Checking => "checking",
            Self::Savings => "savings",
            Self::Credit => "credit",
            Self::Investment => "investment",
            Self::Loan => "loan",
            Self::Cash => "cash",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclaredAccount {
    pub key: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: AccountKind,
    /// A tracking account, outside the budget. Applied at creation and when it changes here.
    #[serde(default)]
    pub off_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclaredGroup {
    pub key: String,
    pub name: String,
    /// The budget's one income group.
    #[serde(default)]
    pub income: bool,
    /// In the order they are shown.
    #[serde(default)]
    pub categories: Vec<DeclaredCategory>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeclaredCategory {
    /// Unique in the budget, not only in its group: the amounts file names it alone.
    pub key: String,
    pub name: String,
    /// Applied when written or changed. Left out, visibility is whatever a person chose.
    #[serde(default)]
    pub hidden: Option<bool>,
}

/// A monthly amount in minor units. It never prints: amounts are private.
#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Amount(pub i64);

impl fmt::Debug for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Amount(..)")
    }
}
