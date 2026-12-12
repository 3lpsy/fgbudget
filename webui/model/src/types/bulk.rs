use serde::{Deserialize, Serialize};

use super::{Id, InboxCounts, TransactionQuery};

/// What a transaction held in the fields a bulk action changes: what its undo writes back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Previous {
    pub id: Id,
    pub category_id: Option<Id>,
    pub payee_id: Option<Id>,
    pub cleared: bool,
}

/// One change made to every selected transaction, in one write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BulkAction {
    SetCategory {
        category_id: Option<Id>,
    },
    SetPayee {
        payee_name: String,
    },
    SetCleared {
        cleared: bool,
    },
    Delete,
    /// The undo: writes back what `BulkDone::previous` held.
    Restore {
        rows: Vec<Previous>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkInput {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<Id>,
    /// Instead of `ids`: every transaction this matches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<TransactionQuery>,
    pub action: BulkAction,
}

/// A selected row the action left alone, and why: `transfer`, `split`, `part`, `reconciled`,
/// `closed_account`, `not_found`, and for the inbox `wrong_kind` and `no_suggestion`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub id: Id,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommonPayee {
    pub id: Id,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkDone {
    pub applied: u32,
    pub skipped: Vec<Skipped>,
    /// What each changed row held before; empty after a delete or a restore.
    #[serde(default)]
    pub previous: Vec<Previous>,
    /// The one payee every recategorized row has, when they share one.
    #[serde(default)]
    pub common_payee: Option<CommonPayee>,
}

/// One answer given to every selected inbox item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum InboxBulkAction {
    /// Each item's sure suggestion; `always` also gives each payee its rule.
    Accept {
        always: bool,
    },
    Categorize {
        category_id: Id,
        always: bool,
    },
    KeepBoth,
    /// Closes the item and changes nothing in the budget.
    Dismiss,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxBulkInput {
    pub ids: Vec<Id>,
    pub action: InboxBulkAction,
}

/// A rule an "always" answer moved, with the category it set before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxMovedRule {
    pub id: Id,
    pub category_id: Id,
}

/// What an "always" answer did to the rules, in the write that filed its items: what Undo
/// takes back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxRules {
    pub made: Vec<Id>,
    pub moved: Vec<InboxMovedRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxBulkDone {
    pub applied: u32,
    pub skipped: Vec<Skipped>,
    #[serde(default)]
    pub rules: InboxRules,
    pub counts: InboxCounts,
}

/// The reasons rows were skipped, counted and worded: `2 transfers, 1 reconciled`.
pub fn skipped_words(skipped: &[Skipped]) -> String {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for row in skipped {
        match counts.iter_mut().find(|(reason, _)| *reason == row.reason) {
            Some((_, count)) => *count += 1,
            None => counts.push((row.reason.as_str(), 1)),
        }
    }
    let worded = counts.into_iter().map(|(reason, count)| {
        let (one, many) = match reason {
            "transfer" => ("transfer", "transfers"),
            "split" => ("split", "splits"),
            "part" => ("part of a split", "parts of splits"),
            "reconciled" => ("reconciled", "reconciled"),
            "closed_account" => ("in a closed account", "in closed accounts"),
            "not_found" => ("no longer there", "no longer there"),
            "stale" => (
                "whose old category or payee is gone",
                "whose old category or payee is gone",
            ),
            "wrong_kind" => ("of another kind", "of another kind"),
            "no_suggestion" => ("without a sure suggestion", "without a sure suggestion"),
            _ => ("skipped", "skipped"),
        };
        format!("{count} {}", if count == 1 { one } else { many })
    });
    worded.collect::<Vec<_>>().join(", ")
}

/// A bulk action's toast: `Categorized 46, skipped 4 (2 transfers, 2 reconciled)`.
pub fn done_words(verb: &str, applied: u32, skipped: &[Skipped]) -> String {
    if skipped.is_empty() {
        format!("{verb} {applied}")
    } else {
        format!(
            "{verb} {applied}, skipped {} ({})",
            skipped.len(),
            skipped_words(skipped)
        )
    }
}
