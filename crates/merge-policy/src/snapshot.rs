use fgbudget_changes::StoredTransaction;
use serde::{Deserialize, Serialize};

use crate::Leg;

pub const SNAPSHOT_VERSION: u32 = 1;

/// What a merge record keeps: both transactions as they were before, and every row the
/// merge wrote as it wrote it, so a later edit can be told from the merge's own work.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub version: u32,
    pub kept: Leg,
    pub absorbed: Leg,
    /// The absorbed row did not exist before this operation. Undo restores an incoming bank
    /// row for a merge, or removes an as-yet unimported generated peer for a transfer.
    pub absorbed_is_virtual: bool,
    pub after: Vec<StoredTransaction>,
}
