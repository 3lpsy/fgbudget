use serde::{Deserialize, Serialize};

use super::Id;
use crate::Month;

/// Where a category goes: into `group_id`, before `before_id` or last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryMove {
    pub group_id: Id,
    #[serde(default)]
    pub before_id: Option<Id>,
}

/// Where a group goes among the expense groups: before `before_id` or last.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupMove {
    #[serde(default)]
    pub before_id: Option<Id>,
}

/// How much one category is used, and whether the server's configuration declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryUse {
    pub category_id: Id,
    /// Transactions in the month asked about, a split counted once.
    pub month_count: u32,
    /// Transactions in all: what a delete moves.
    pub total_count: u32,
    /// The declaration is applied again at every start; an edit made here is kept.
    pub declared: bool,
    /// Its name, group or visibility is no longer what the declaration gave it.
    #[serde(default)]
    pub diverged: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryUsage {
    pub month: Month,
    pub categories: Vec<CategoryUse>,
    pub declared_group_ids: Vec<Id>,
    /// The declared groups whose name is no longer the declared one.
    #[serde(default)]
    pub diverged_group_ids: Vec<Id>,
}

impl CategoryUsage {
    pub fn of(&self, category_id: &str) -> Option<&CategoryUse> {
        self.categories
            .iter()
            .find(|used| used.category_id == category_id)
    }

    pub fn is_declared_group(&self, group_id: &str) -> bool {
        self.declared_group_ids.iter().any(|id| id == group_id)
    }

    pub fn is_diverged_group(&self, group_id: &str) -> bool {
        self.diverged_group_ids.iter().any(|id| id == group_id)
    }
}

/// One payee's share of a category over a period. `amount` is signed: negative is money out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopPayee {
    pub payee_id: Option<Id>,
    /// Empty when the transactions have no payee.
    pub payee_name: String,
    pub count: u32,
    pub amount: i64,
}

/// How many transactions a query lists in all, and what they add up to. With a category in
/// the query, only the parts of a split that are in it are summed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionSummary {
    pub count: u64,
    pub amount: i64,
}
