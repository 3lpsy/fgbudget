use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

/// One category's spending, a positive value per month of the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategorySeriesData {
    pub category_id: String,
    pub category_name: String,
    pub group_name: String,
    pub spent: Vec<i64>,
    /// True for a pseudo category, which is in no group; left out for a stored one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pseudo: bool,
}

/// A month's plan against what happened, both positive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPointData {
    pub month: String,
    pub budgeted: i64,
    pub spent: i64,
}

impl ResponsableData for PlanPointData {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpendingReportData {
    pub months: Vec<String>,
    pub categories: Vec<CategorySeriesData>,
    pub plan: Vec<PlanPointData>,
}

impl ResponsableData for SpendingReportData {}

/// The months of a report, `YYYY-MM` each, both included.
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpendingQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    pub from: String,
    pub to: String,
}
