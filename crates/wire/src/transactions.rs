use fgbudget_wire_meta::{CursorPage, ResponsableData};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::MergedData;
use crate::validate::{validate_id, validate_notes, validate_search, validate_typed_payee};

/// One part of a split.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitData {
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub amount: i64,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionData {
    pub id: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub account_id: String,
    pub account_name: String,
    pub payee_id: Option<String>,
    /// Empty when there is none; "Transfer to …" or "Transfer from …" for a transfer.
    pub payee_name: String,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    /// UTC with millisecond precision. Absent when the current assignment is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categorized_at: Option<String>,
    pub amount: i64,
    pub notes: String,
    pub cleared: bool,
    pub reconciled: bool,
    /// It came from a bank or a file import, not from a person.
    pub imported: bool,
    /// Imported and not cleared: the bank had not posted it.
    pub pending: bool,
    pub transfer_account_id: Option<String>,
    pub transfer_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_transaction_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_transfer_text: bool,
    pub splits: Vec<SplitData>,
    pub needs_category: bool,
    /// Present only on a transaction other transactions were merged into.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged: Option<MergedData>,
    /// The recurring item it is linked to, when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurring_id: Option<String>,
    // The received message it was matched to or made from, present only when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail_id: Option<String>,
}

impl ResponsableData for TransactionData {}

/// The whole transaction as it read when excluded, including its linked row count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IgnoredTransactionData {
    pub id: String,
    pub date: String,
    pub account_name: String,
    pub payee_name: String,
    pub amount: i64,
    pub ignored_at: i64,
    pub member_count: u32,
}
impl ResponsableData for IgnoredTransactionData {}

/// One page of the list. `next` is the cursor of the page after it, `null` on the last.
pub type TransactionPageData = CursorPage<TransactionData>;

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SplitStoreData {
    #[validate(custom(function = "validate_id"))]
    pub category_id: Option<String>,
    pub amount: i64,
    #[serde(default)]
    #[validate(custom(function = "validate_notes"))]
    pub notes: String,
}

/// A transaction as a person enters it; the same shape makes one and replaces one.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionStoreData {
    /// `YYYY-MM-DD`.
    pub date: String,
    #[validate(custom(function = "validate_id"))]
    pub account_id: String,
    #[validate(custom(function = "validate_typed_payee"))]
    pub payee_name: String,
    #[validate(custom(function = "validate_id"))]
    pub category_id: Option<String>,
    pub amount: i64,
    #[validate(custom(function = "validate_notes"))]
    pub notes: String,
    pub cleared: bool,
    #[validate(custom(function = "validate_id"))]
    pub transfer_account_id: Option<String>,
    #[validate(nested, length(max = 100, message = "A split has at most 100 parts"))]
    pub splits: Vec<SplitStoreData>,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionSort {
    #[default]
    Date,
    CategorizedAt,
    Amount,
}

#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    Asc,
    #[default]
    Desc,
}

impl TransactionSort {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Date => "date",
            Self::CategorizedAt => "categorized_at",
            Self::Amount => "amount",
        }
    }
}

impl SortDirection {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Asc => "asc",
            Self::Desc => "desc",
        }
    }
}

/// The list's query. `size` is 1 to the server's `api.max_page_size`, its default when left
/// out; `after` is a page's `next`.
#[cfg_attr(feature = "tool-schemas", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<TransactionSort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<SortDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub account_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub category_id: Option<String>,
    /// Any category of this group, a split part's too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub category_group_id: Option<String>,
    /// Matches a split part too, as the category does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub payee_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[validate(custom(function = "validate_search"))]
    pub search: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncategorized: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncleared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(range(min = 1, message = "size is at least 1"))]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(length(min = 1, max = 256, message = "after is a page's next"))]
    pub after: Option<String>,
}

/// How many transactions a query lists in all, and what their rows add up to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionSummaryData {
    pub count: u64,
    pub amount: i64,
}

impl ResponsableData for TransactionSummaryData {}

/// The list's filters without its paging: a summary is of the whole list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Validate, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransactionSummaryQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub account_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub category_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub category_group_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[validate(custom(function = "validate_id"))]
    pub payee_id: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[validate(custom(function = "validate_search"))]
    pub search: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncategorized: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncleared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}
