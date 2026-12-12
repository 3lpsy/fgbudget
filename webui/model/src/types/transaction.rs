use serde::{Deserialize, Serialize};

use super::{Id, Merged};
use crate::Date;

/// One part of a split transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Split {
    pub category_id: Option<Id>,
    pub category_name: Option<String>,
    pub amount: i64,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: Id,
    pub date: Date,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub categorized_at: Option<String>,
    pub account_id: Id,
    pub account_name: String,
    pub payee_id: Option<Id>,
    pub payee_name: String,
    pub category_id: Option<Id>,
    pub category_name: Option<String>,
    /// Negative is money out of the account.
    pub amount: i64,
    pub notes: String,
    pub cleared: bool,
    pub reconciled: bool,
    /// It came from a bank or a file import, not from a person.
    #[serde(default)]
    pub imported: bool,
    /// Seen at the bank but not posted; the bank may still change or drop it.
    pub pending: bool,
    /// The other account of a transfer.
    pub transfer_account_id: Option<Id>,
    pub transfer_account_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer_transaction_id: Option<Id>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_transfer_text: bool,
    /// Empty unless split. The parts sum to `amount`.
    pub splits: Vec<Split>,
    /// On a budgeted account, not a transfer, and neither categorized nor split.
    pub needs_category: bool,
    /// Present only on a transaction others were merged into, and on both halves of a linked
    /// transfer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged: Option<Merged>,
    /// The recurring item it is linked to, when it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recurring_id: Option<Id>,
    /// The received message it was matched to or made from, while received mail is on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mail_id: Option<Id>,
}

impl Transaction {
    pub fn is_transfer(&self) -> bool {
        self.transfer_account_id.is_some()
    }

    pub fn is_split(&self) -> bool {
        !self.splits.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SplitInput {
    pub category_id: Option<Id>,
    pub amount: i64,
    #[serde(default)]
    pub notes: String,
}

/// A whole transaction as a form sends it, for a create or a replace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionInput {
    pub date: Date,
    pub account_id: Id,
    /// The server finds the payee by name or makes it. Empty for none.
    pub payee_name: String,
    pub category_id: Option<Id>,
    pub amount: i64,
    pub notes: String,
    pub cleared: bool,
    /// Set for a transfer; the server keeps the other account's side in step.
    pub transfer_account_id: Option<Id>,
    /// Empty, or parts that sum to `amount` exactly.
    pub splits: Vec<SplitInput>,
}

/// Which transactions a list shows. Every field narrows; the default is everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionQuery {
    // Sorting belongs to the list URL; bulk edits serialize only its filters.
    #[serde(skip)]
    pub sort: super::TransactionSort,
    #[serde(skip)]
    pub direction: super::SortDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account_id: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_id: Option<Id>,
    /// Any category of this group, a split part's too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_group_id: Option<Id>,
    /// Matches a split part too, as the category does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payee_id: Option<Id>,
    /// Payee, notes, category, account or amount text, without regard to case.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub search: String,
    /// Only transactions that still need a category.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncategorized: bool,
    /// Only transactions the bank has not cleared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncleared: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Date>,
}

impl TransactionQuery {
    pub fn is_narrowed(&self) -> bool {
        *self
            != Self {
                sort: self.sort,
                direction: self.direction,
                ..Self::default()
            }
    }

    /// Whether `transaction` belongs in the list. The server applies the same rule, and the
    /// group's as well: a transaction does not say which group its category is in.
    pub fn is_match(&self, transaction: &Transaction) -> bool {
        let in_account = self
            .account_id
            .as_ref()
            .is_none_or(|id| *id == transaction.account_id);
        let in_category = self.category_id.as_ref().is_none_or(|id| {
            transaction.category_id.as_ref() == Some(id)
                || transaction
                    .splits
                    .iter()
                    .any(|split| split.category_id.as_ref() == Some(id))
        });
        // A split's parts carry no payee of their own here: the whole transaction's counts.
        let of_payee = self
            .payee_id
            .as_ref()
            .is_none_or(|id| transaction.payee_id.as_ref() == Some(id));
        let in_range = self.from.is_none_or(|from| transaction.date >= from)
            && self.to.is_none_or(|to| transaction.date <= to);
        in_account
            && in_category
            && of_payee
            && in_range
            && (!self.uncategorized || transaction.needs_category)
            && (!self.uncleared || !transaction.cleared)
            && self.is_search_match(transaction)
    }

    fn is_search_match(&self, transaction: &Transaction) -> bool {
        let needle = self.search.trim().to_lowercase();
        if needle.is_empty() {
            return true;
        }
        // An amount of either sign, written as money: exactly that much, as the server reads it.
        let amount = fgbudget_webui_money::parse(&needle).ok().map(i64::abs);
        let split_names = transaction
            .splits
            .iter()
            .filter_map(|split| split.category_name.as_deref());
        [
            Some(transaction.payee_name.as_str()),
            Some(transaction.notes.as_str()),
            transaction.category_name.as_deref(),
        ]
        .into_iter()
        .flatten()
        .chain(split_names)
        .any(|text| text.to_lowercase().contains(&needle))
            || amount == Some(transaction.amount.abs())
    }
}
