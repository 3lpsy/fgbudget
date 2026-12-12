use fgbudget_merge::Kind;
use fgbudget_orm::inbox_item;
use serde::{Deserialize, Serialize};

use crate::InboxError;

/// A category proposed for one transaction, as stored. The id is one of the budget's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredSuggestion {
    pub category_id: String,
    /// 0 to 100.
    pub confidence: u8,
    pub reason: String,
}

/// What a `categorize` item stores.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct CategorizePayload {
    pub suggestion: Option<StoredSuggestion>,
    /// Whether the question is closed: history or the model answered, or there was nothing
    /// to ask. False after any model failure, and the next maintenance run asks again.
    pub is_settled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StoredLine {
    pub description: String,
    /// Positive minor units.
    pub amount: i64,
    pub category_id: Option<String>,
}

/// What a `receipt` item stores: the receipt as the UI lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ReceiptPayload {
    pub merchant: String,
    pub reference: Option<String>,
    pub lines: Vec<StoredLine>,
    /// What the total holds beyond the lines: tax, tip, shipping. Never negative.
    pub extra: i64,
}

/// What a `duplicate` item stores: whether the pair is offered as one transfer's two halves
/// and not as one purchase. An item opened before transfers were offered stores nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct DuplicatePayload {
    pub link: Option<String>,
}

impl DuplicatePayload {
    pub(crate) fn of(link: Kind) -> Self {
        Self {
            link: (link == Kind::Transfer).then(|| link.as_str().to_owned()),
        }
    }

    pub(crate) fn link(&self) -> Kind {
        let stored = self.link.as_deref().and_then(Kind::parse);
        stored.unwrap_or_default()
    }
}

/// What a `duplicate` item proposes for its two transactions.
pub(crate) fn link_of(item: &inbox_item::Model) -> Result<Kind, InboxError> {
    Ok(read::<DuplicatePayload>(item)?.link())
}

pub(crate) fn read<T: for<'de> Deserialize<'de>>(
    item: &inbox_item::Model,
) -> Result<T, InboxError> {
    serde_json::from_str(&item.payload).map_err(|_| InboxError::Payload)
}

pub(crate) fn write<T: Serialize>(payload: &T) -> Result<String, InboxError> {
    serde_json::to_string(payload).map_err(|_| InboxError::Payload)
}
