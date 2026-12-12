use crate::InboxCounts;
use serde::{Deserialize, Serialize};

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
pub struct InboxRescanSkip {
    pub id: String,
    pub reason: InboxRescanSkipReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxRescanDone {
    pub refreshed: u32,
    pub skipped: Vec<InboxRescanSkip>,
    pub counts: InboxCounts,
}
