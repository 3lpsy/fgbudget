use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::TransactionData;
use crate::validate::validate_id;

/// What joins two transactions: a merge into one, or a link as the two halves of a transfer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeKind {
    #[default]
    Merge,
    Transfer,
}

/// The merges standing on a transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergedData {
    /// How many transactions were merged into this one and not split apart since.
    pub count: u32,
    /// False while the transaction is reconciled or its account closed.
    pub can_split: bool,
    /// What a split-apart undoes first: the newest of them.
    #[serde(default)]
    pub kind: MergeKind,
}

/// `POST /transactions/{id}/merge` and `/link-transfer`: the transaction to merge into the
/// one in the path, or to link with it as the other half of a transfer.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MergeStoreData {
    #[validate(custom(function = "validate_id"))]
    pub other_id: String,
}

/// The peer account and, when already imported, the exact transaction chosen there.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConfirmTransferData {
    #[validate(custom(function = "validate_id"))]
    pub account_id: String,
    #[validate(custom(function = "validate_id"))]
    pub other_id: Option<String>,
    #[validate(custom(function = "validate_id"))]
    pub category_id: Option<String>,
}

/// Where a transaction came from, as far as the budget's log says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeSource {
    /// A bank or a file import brought it.
    Bank,
    /// An Actual client entered it: a phone or a desktop app.
    Phone,
    /// Entered through this server, or older than the budget's log.
    Manual,
}

/// A transaction that may be the same purchase as the one asked about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeCandidateData {
    pub transaction: TransactionData,
    pub source: MergeSource,
    /// 1 to 100; the list is sorted by it, highest first.
    pub score: u8,
    /// The difference between the two amounts, in minor units, never negative.
    pub amount_off: i64,
    pub days_apart: u32,
    /// It lies in the other account of the transfer asked about.
    pub counterpart: bool,
    /// What the two would become: `merge` is offered to `/merge`, `transfer` to
    /// `/link-transfer`.
    #[serde(default)]
    pub link: MergeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergeCandidatesData {
    pub items: Vec<MergeCandidateData>,
}

impl ResponsableData for MergeCandidatesData {}

/// What a split-apart left: the transaction that came back, and the one that had absorbed
/// it, `null` when that one was deleted since the merge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitApartData {
    pub kept: Option<TransactionData>,
    pub restored: TransactionData,
}

impl ResponsableData for SplitApartData {}
