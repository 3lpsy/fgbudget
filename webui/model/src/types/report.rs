use serde::{Deserialize, Serialize};

use super::Id;
use crate::Month;

/// One category's spending, a value per month of the report. Positive: money spent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategorySeries {
    pub category_id: Id,
    pub category_name: String,
    pub group_name: String,
    pub spent: Vec<i64>,
    /// True for the Uncategorized pseudo category, which is in no group.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pseudo: bool,
}

impl CategorySeries {
    pub fn total(&self) -> i64 {
        self.spent.iter().sum()
    }
}

/// A month's plan against what happened. Both positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPoint {
    pub month: Month,
    pub budgeted: i64,
    pub spent: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpendingReport {
    pub months: Vec<Month>,
    /// Largest total first.
    pub categories: Vec<CategorySeries>,
    pub plan: Vec<PlanPoint>,
}

impl SpendingReport {
    /// The pseudo category's series, when the period has spending without a category.
    pub fn uncategorized(&self) -> Option<&CategorySeries> {
        self.categories.iter().find(|series| series.pseudo)
    }
}
