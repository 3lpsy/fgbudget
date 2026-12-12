use chrono::{DateTime, Utc};
use fgbudget_actual_queries::Transaction;
use fgbudget_merge::Kind as MergeKind;
use fgbudget_queries::count_open_inbox_items;
use fgbudget_writes::live_file;

use crate::{Inbox, InboxError};

/// How many items wait, by kind, as `GET /api/v1/inbox/counts` answers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub total: u32,
    pub categorize: u32,
    pub receipts: u32,
    pub duplicates: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuggestionView {
    pub category_id: String,
    pub category_name: String,
    /// The API's `confidence`: `high` when true, `low` otherwise.
    pub is_sure: bool,
    /// 0 to 100, behind `is_sure`.
    pub confidence: u8,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptLineView {
    pub description: String,
    /// Positive minor units.
    pub amount: i64,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptView {
    pub merchant: String,
    pub reference: Option<String>,
    pub lines: Vec<ReceiptLineView>,
    /// Tax, tip and shipping together. Positive.
    pub extra: i64,
    /// The lines and `extra` added up.
    pub total: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemKind {
    Categorize {
        suggestion: Option<SuggestionView>,
    },
    Receipt {
        receipt: ReceiptView,
    },
    /// `other` is the transaction a person entered, or of a proposed transfer (`link`) the
    /// row of the other account. Who entered it is not recorded: none.
    Duplicate {
        other: Box<Transaction>,
        entered_by: Option<String>,
        link: MergeKind,
    },
}

/// One waiting item with the transaction it is about, as `GET /api/v1/inbox` lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub created_at: DateTime<Utc>,
    pub transaction: Transaction,
    pub kind: ItemKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InboxView {
    pub counts: Counts,
    /// Newest first.
    pub items: Vec<Item>,
}

/// One page of the waiting items, newest first and then by id.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemPage {
    pub items: Vec<Item>,
    /// Where the next page starts: when the last stored item was opened and its id. None on
    /// the last page.
    pub next: Option<(DateTime<Utc>, String)>,
}

fn count(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

impl Inbox {
    /// The counts alone, from the stored items.
    pub async fn counts(&self, file_id: &str) -> Result<Counts, InboxError> {
        let (file, _) = live_file(&self.db, file_id).await?;
        let stored = count_open_inbox_items(&self.db, &file.id).await?;
        Ok(Counts {
            total: count(stored.categorize + stored.receipts + stored.duplicates),
            categorize: count(stored.categorize),
            receipts: count(stored.receipts),
            duplicates: count(stored.duplicates),
        })
    }
}
