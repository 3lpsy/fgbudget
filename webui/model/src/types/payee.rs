use serde::{Deserialize, Serialize};

use super::Id;
use crate::Date;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payee {
    pub id: Id,
    pub name: String,
    pub transaction_count: u32,
    pub last_used: Option<Date>,
    /// The category a rule gives this payee, if one does.
    pub rule_category_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayeeInput {
    pub name: String,
}

/// The payees that become one: each listed payee's transactions and rules go to the target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergePayeesInput {
    pub payee_ids: Vec<Id>,
}
