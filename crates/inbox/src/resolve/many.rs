use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::transaction;
use fgbudget_changes::Now;
use fgbudget_orm::inbox_item::{self, Kind, RESOLUTION_DISMISSED, STATE_OPEN};
use fgbudget_queries::{find_inbox_item, resolve_inbox_item};
use fgbudget_sync_core::Change;
use fgbudget_writes::{apply_changes, live_file};
use sea_orm::ConnectionTrait;

use super::answer::Resolution;
use super::duplicate::keep_both;
use super::rule::{RuleChanges, always_rule, rule_key};
use super::run::set_category;
use crate::stale::is_filed;
use crate::suggest::Categories;
use crate::{Inbox, InboxError};

/// One answer for many items (`docs/internal/API.md`, `POST /api/v1/inbox/bulk`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BulkAnswer {
    /// Take each item's sure suggestion; `always` also gives each payee its rule.
    Accept { always: bool },
    /// File each `categorize` item's transaction; `always` also gives each payee its rule.
    Categorize { category_id: String, always: bool },
    /// Each `duplicate` item's two transactions are two purchases.
    KeepBoth,
    /// Close each item and leave the budget as it is.
    Dismiss,
}

/// Why a bulk answer left one item alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkSkip {
    /// No such open item, or its transaction is gone or was filed elsewhere.
    NotFound,
    WrongKind,
    NoSuggestion,
}

/// What a bulk answer did: how many items it closed, each one it left with the reason, and
/// what `always` did to the rules in the same write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BulkAnswered {
    pub applied: u32,
    pub skipped: Vec<(String, BulkSkip)>,
    pub rules: RuleChanges,
}

/// What is left to do for one item once the budget is written.
struct Closing {
    item: inbox_item::Model,
    word: &'static str,
    /// The pair is remembered as two purchases.
    is_distinct: bool,
}

enum Planned {
    Close(Closing),
    Skip(BulkSkip),
    /// Filed in a client since the item opened: that choice stands, and the item is done.
    Stale(inbox_item::Model),
}

/// The one write a bulk answer builds: its budget changes, the category each rule key was
/// given, and what that does to the rules.
#[derive(Default)]
struct Write {
    changes: Vec<Change>,
    ruled: HashMap<String, String>,
    rules: RuleChanges,
}

fn close(item: inbox_item::Model, word: &'static str) -> Closing {
    Closing {
        item,
        word,
        is_distinct: false,
    }
}

impl Inbox {
    /// Answers many open items the same way in one write under the file's lease, rules
    /// included. An item the answer does not fit is skipped with its reason. A category the
    /// budget does not show, or `always` giving one payee two categories, refuses the whole
    /// call before anything is written.
    pub async fn resolve_many(
        &self,
        file_id: &str,
        item_ids: &[String],
        answer: &BulkAnswer,
        at: DateTime<Utc>,
    ) -> Result<BulkAnswered, InboxError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let now = self.now(at)?;
        let mut lease = self.budgets.lock(&id).await;
        let mut done = BulkAnswered::default();
        let (mut closing, mut stale, mut write) = (Vec::new(), Vec::new(), Write::default());
        {
            let budget = lease.budget(&file, now.millis).await?;
            let categories = Categories::load(budget.db()).await?;
            if let BulkAnswer::Categorize { category_id, .. } = answer
                && !categories.is_suggestable(category_id)
            {
                return Err(InboxError::Invalid(
                    "category_id must name a category the budget shows",
                ));
            }
            let mut seen = HashSet::new();
            for item_id in item_ids {
                if !seen.insert(item_id.as_str()) {
                    continue;
                }
                let found = find_inbox_item(&self.db, &file.id, item_id).await?;
                let Some(item) = found.filter(|item| item.state == STATE_OPEN) else {
                    done.skipped.push((item_id.clone(), BulkSkip::NotFound));
                    continue;
                };
                let scope = (budget.db(), now, &categories);
                match self.plan(scope, item, answer, &mut write).await? {
                    Planned::Close(one) => closing.push(one),
                    Planned::Skip(why) => done.skipped.push((item_id.clone(), why)),
                    Planned::Stale(item) => {
                        stale.push(item);
                        done.skipped.push((item_id.clone(), BulkSkip::NotFound));
                    }
                }
            }
        }
        for item in stale {
            resolve_inbox_item(&self.db, item, "stale", at).await?;
        }
        apply_changes(&mut lease, &file, &write.changes, now.millis).await?;
        done.rules = write.rules;
        for one in closing {
            if one.is_distinct {
                keep_both(&self.db, &one.item, at).await?;
            }
            if resolve_inbox_item(&self.db, one.item, one.word, at).await? {
                done.applied += 1;
            }
        }
        Ok(done)
    }

    /// What the answer means for one open item, with its budget changes added to `write`.
    async fn plan<C: ConnectionTrait>(
        &self,
        (db, now, categories): (&C, Now, &Categories),
        item: inbox_item::Model,
        answer: &BulkAnswer,
        write: &mut Write,
    ) -> Result<Planned, InboxError> {
        let kind = Kind::parse(&item.kind).ok_or(InboxError::Payload)?;
        let (category, always) = match (answer, kind) {
            (BulkAnswer::Dismiss, Kind::Categorize) => {
                return Ok(Planned::Close(close(item, RESOLUTION_DISMISSED)));
            }
            // Set aside unsplit: only a person's "Not a match" unties its message.
            (BulkAnswer::Dismiss, Kind::Receipt) => {
                let word = Resolution::KeepWhole { category_id: None }.word();
                return Ok(Planned::Close(close(item, word)));
            }
            (BulkAnswer::Dismiss | BulkAnswer::KeepBoth, Kind::Duplicate) => {
                let mut one = close(item, Resolution::KeepBoth.word());
                one.is_distinct = true;
                return Ok(Planned::Close(one));
            }
            (BulkAnswer::Accept { always }, Kind::Categorize) => {
                match self.sure_category(&item, categories)? {
                    Some(category) => (category, *always),
                    None => return Ok(Planned::Skip(BulkSkip::NoSuggestion)),
                }
            }
            (BulkAnswer::Accept { .. }, _) => return Ok(Planned::Skip(BulkSkip::NoSuggestion)),
            (
                BulkAnswer::Categorize {
                    category_id,
                    always,
                },
                Kind::Categorize,
            ) => (category_id.clone(), *always),
            (BulkAnswer::KeepBoth | BulkAnswer::Categorize { .. }, _) => {
                return Ok(Planned::Skip(BulkSkip::WrongKind));
            }
        };
        let Some(about) = transaction(db, &item.transaction_id).await? else {
            return Ok(Planned::Skip(BulkSkip::NotFound));
        };
        if is_filed(&about) {
            return Ok(Planned::Stale(item));
        }
        write
            .changes
            .extend(set_category(db, now, &about, &category).await?);
        // Built against the budget as it is: the second item of a payee would not see the
        // first one's rule and would make it again.
        if always && let Some(key) = rule_key(&about) {
            match write.ruled.get(&key) {
                Some(given) if *given != category => {
                    return Err(InboxError::Invalid(
                        "an always answer cannot give one payee two categories",
                    ));
                }
                Some(_) => {}
                None => {
                    let (changes, rules) = always_rule(db, &about, &category).await?;
                    write.changes.extend(changes);
                    write.rules.made.extend(rules.made);
                    write.rules.moved.extend(rules.moved);
                    write.ruled.insert(key, category.clone());
                }
            }
        }
        let word = Resolution::Categorize {
            category_id: category,
            always,
        }
        .word();
        Ok(Planned::Close(close(item, word)))
    }
}
