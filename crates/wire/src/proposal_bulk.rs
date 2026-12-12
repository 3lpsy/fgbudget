use std::collections::BTreeMap;

use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::validate::{invalid, validate_ids};
use crate::{BULK_HARD_MAX, ProposalUndoData};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProposalBulkActionData {
    Approve,
    Reject,
}

/// `POST /proposals/bulk`: one decision for many proposals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalBulkData {
    pub ids: Vec<String>,
    pub action: ProposalBulkActionData,
    /// Each approval's `revised_at` as the person was shown it, as for one approval; an id
    /// left out had none. Without the map, as without `revised_at` there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revised_at: Option<BTreeMap<String, i64>>,
}

impl Validate for ProposalBulkData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if self.ids.is_empty() || self.ids.len() > BULK_HARD_MAX {
            errors.add("ids", invalid("Name 1 to 5000 proposals at a time"));
        }
        if let Err(error) = validate_ids(&self.ids) {
            errors.add("ids", error);
        }
        if let Some(shown) = &self.revised_at
            && (shown.len() > BULK_HARD_MAX || shown.values().any(|at| *at < 0))
        {
            errors.add(
                "revised_at",
                invalid("Name at most 5000 times, none negative"),
            );
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// Why a bulk decision left one proposal as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalSkipReason {
    /// No proposal of this budget has the id.
    NotFound,
    /// Already decided, or expired.
    NotPending,
    /// The budget moved since it was proposed; its preview was replaced and it still waits.
    Stale,
    /// It could not be applied; the proposal says why.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalSkipData {
    pub id: String,
    pub reason: ProposalSkipReason,
}

/// What a bulk decision did, what takes each applied one back, and how many still wait.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalBulkResultData {
    pub applied: u32,
    pub skipped: Vec<ProposalSkipData>,
    pub undo: Vec<ProposalUndoData>,
    pub pending: u32,
}

impl ResponsableData for ProposalBulkResultData {}
