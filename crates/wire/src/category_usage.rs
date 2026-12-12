use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

/// How much one category is used, whether this server's declared budgets hold it, and
/// whether a person changed it since.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryUseData {
    pub category_id: String,
    /// Transactions dated in the month asked about, a split counted once.
    pub month_count: u32,
    /// Transactions in all: what the list shows for the category.
    pub total_count: u32,
    pub declared: bool,
    /// A person gave the declared category another name, group or visibility; it stays so.
    #[serde(default)]
    pub diverged: bool,
}

/// Every live category's use, in the order the groups list them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryUsageData {
    /// `YYYY-MM`.
    pub month: String,
    pub categories: Vec<CategoryUseData>,
    pub declared_group_ids: Vec<String>,
    /// The declared groups a person renamed.
    #[serde(default)]
    pub diverged_group_ids: Vec<String>,
}

impl ResponsableData for CategoryUsageData {}

/// The month `month_count` counts, `YYYY-MM`.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryUsageQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    pub month: String,
}

/// One payee's share of a category over a period. `amount` is signed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopPayeeData {
    pub payee_id: Option<String>,
    /// The account's name for a transfer; empty when the rows have no payee.
    pub payee_name: String,
    pub count: u32,
    pub amount: i64,
}

impl ResponsableData for TopPayeeData {}

/// The days a category's payees are added up over, `YYYY-MM-DD` each, both included.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopPayeesQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}
