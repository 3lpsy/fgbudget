use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};
use validator::{Validate, ValidationErrors};

use crate::validate::{invalid, validate_id, validate_ids};
use crate::{BULK_HARD_MAX, BulkSkipData, MergeKind, SplitStoreData, TransactionData};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    High,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuggestionData {
    pub category_id: String,
    pub category_name: String,
    pub confidence: Confidence,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptLineData {
    pub description: String,
    /// Positive minor units.
    pub amount: i64,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptData {
    pub merchant: String,
    pub reference: Option<String>,
    pub lines: Vec<ReceiptLineData>,
    pub extra: i64,
    pub total: i64,
}

/// What an inbox item asks, flattened into the item under `kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InboxKindData {
    Categorize {
        suggestion: Option<SuggestionData>,
    },
    Receipt {
        receipt: ReceiptData,
    },
    Duplicate {
        other: Box<TransactionData>,
        entered_by: Option<String>,
        /// `transfer`: the two are offered as the halves of one transfer, not as one purchase.
        #[serde(default)]
        link: MergeKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxItemData {
    pub id: String,
    pub transaction: TransactionData,
    #[serde(flatten)]
    pub kind: InboxKindData,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxCountsData {
    pub total: u32,
    pub categorize: u32,
    pub receipts: u32,
    pub duplicates: u32,
}

impl ResponsableData for InboxCountsData {}

/// The inbox. `enabled` is false on a server where nothing fills it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxData {
    pub enabled: bool,
    pub counts: InboxCountsData,
    pub items: Vec<InboxItemData>,
}

impl ResponsableData for InboxData {}
impl ResponsableData for InboxItemData {}

/// A person's answer to one inbox item.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResolutionData {
    Categorize { category_id: String, always: bool },
    SplitByReceipt { splits: Vec<SplitStoreData> },
    KeepWhole { category_id: Option<String> },
    RejectReceipt,
    Merge,
    KeepBoth,
}

const MAX_PARTS: usize = 100;

fn check_id(errors: &mut ValidationErrors, id: &str) {
    if let Err(error) = validate_id(id) {
        errors.add("category_id", error);
    }
}

impl Validate for ResolutionData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        match self {
            Self::Categorize { category_id, .. } => check_id(&mut errors, category_id),
            Self::KeepWhole { category_id } => {
                if let Some(id) = category_id {
                    check_id(&mut errors, id);
                }
            }
            Self::SplitByReceipt { splits } => {
                if splits.is_empty() || splits.len() > MAX_PARTS {
                    errors.add("splits", invalid("A split has 1 to 100 parts"));
                }
                for split in splits {
                    split.validate()?;
                }
            }
            Self::RejectReceipt | Self::Merge | Self::KeepBoth => {}
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// The items whose sure suggestion to accept.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcceptData {
    #[validate(
        length(max = 200, message = "Accept at most 200 items at a time"),
        custom(function = "validate_ids")
    )]
    pub ids: Vec<String>,
}

/// How many suggestions a batch took, and the counts after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptedData {
    pub accepted: u32,
    pub counts: InboxCountsData,
}

impl ResponsableData for AcceptedData {}

/// One answer for many inbox items.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum InboxBulkActionData {
    /// Each item's sure suggestion; `always` also gives each payee its rule.
    Accept {
        #[serde(default)]
        always: bool,
    },
    Categorize {
        category_id: String,
        #[serde(default)]
        always: bool,
    },
    KeepBoth,
    Dismiss,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InboxBulkData {
    pub ids: Vec<String>,
    pub action: InboxBulkActionData,
}

impl Validate for InboxBulkData {
    fn validate(&self) -> Result<(), ValidationErrors> {
        let mut errors = ValidationErrors::new();
        if self.ids.is_empty() || self.ids.len() > BULK_HARD_MAX {
            errors.add("ids", invalid("Name 1 to 5000 items at a time"));
        }
        if let Err(error) = validate_ids(&self.ids) {
            errors.add("ids", error);
        }
        if let InboxBulkActionData::Categorize { category_id, .. } = &self.action {
            check_id(&mut errors, category_id);
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// A rule an always answer moved, with the category it set before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxMovedRuleData {
    pub id: String,
    pub category_id: String,
}

/// What an always answer did to the rules, in the same write as its filing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxRulesData {
    pub made: Vec<String>,
    pub moved: Vec<InboxMovedRuleData>,
}

/// What a bulk answer did, and the counts after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxBulkResultData {
    pub applied: u32,
    pub skipped: Vec<BulkSkipData>,
    pub rules: InboxRulesData,
    pub counts: InboxCountsData,
}

impl ResponsableData for InboxBulkResultData {}
