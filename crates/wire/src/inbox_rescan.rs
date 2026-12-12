use crate::InboxCountsData;
use crate::validate::validate_ids;
use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InboxRescanData {
    #[validate(length(min = 1, max = 200), custom(function = "validate_ids"))]
    pub ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InboxRescanSkipReason {
    NotFound,
    WrongKind,
    Changed,
    NotApplicable,
    ModelFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxRescanSkipData {
    pub id: String,
    pub reason: InboxRescanSkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxRescanResultData {
    pub refreshed: u32,
    pub skipped: Vec<InboxRescanSkipData>,
    pub counts: InboxCountsData,
}
impl ResponsableData for InboxRescanResultData {}
