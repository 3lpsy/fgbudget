use std::collections::HashSet;

use chrono::NaiveDate;
use fgbudget_receipts::matching::{AmountMatch, Ranked, clearly_best, similarity};

use crate::Entry;

/// One budget transaction a job may tie an entry to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub date: NaiveDate,
    /// Signed as the budget stores it.
    pub amount_minor: i64,
    /// The payee's name, else the bank's text.
    pub payee: String,
    pub category_id: Option<String>,
    /// The notes and the details text, upper case, where an order number is looked for.
    pub searchable: String,
}

/// Which entry went with which transaction, by index, and how many entries had no single
/// clear transaction. Each entry and each transaction is in at most one tie.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tied {
    pub ties: Vec<(usize, usize)>,
    pub unclear: u32,
}

/// Ties entries to transactions. An order number exactly one transaction holds as a whole
/// token ties first; then an equal absolute amount within `window_days`, where only a clearly
/// best candidate (the only one, or a payee that resembles the entry far more) ties. Nothing else
/// does: an entry's day is when it was ordered, not charged, so a nearer date is no reason to tie.
pub fn tie(entries: &[Entry], candidates: &[Candidate], window_days: u32) -> Tied {
    let mut taken: HashSet<usize> = HashSet::new();
    let mut tied = Tied::default();
    let mut left = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let by_order = entry.order.as_deref().and_then(|order| {
            let mut holding = candidates.iter().enumerate().filter(|(index, candidate)| {
                !taken.contains(index) && is_whole_token(&candidate.searchable, order)
            });
            let first = holding.next();
            first
                .filter(|_| holding.next().is_none())
                .map(|(index, _)| index)
        });
        match by_order {
            Some(index) => {
                taken.insert(index);
                tied.ties.push((at, index));
            }
            None => left.push(at),
        }
    }
    let window = i64::from(window_days);
    for at in left {
        let entry = &entries[at];
        let ranked: Vec<(usize, Ranked)> = candidates
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                let days = (candidate.date - entry.date).num_days();
                !taken.contains(index)
                    && candidate.amount_minor.unsigned_abs() == entry.amount_minor.unsigned_abs()
                    && days.abs() <= window
            })
            .map(|(index, candidate)| (index, ranked(candidate, entry)))
            .collect();
        let mut ranked = ranked;
        ranked.sort_by_key(|(_, found)| std::cmp::Reverse(found.payee_similarity));
        let order: Vec<Ranked> = ranked.iter().map(|(_, found)| found.clone()).collect();
        let best = clearly_best(&order).and_then(|best| {
            ranked
                .iter()
                .find(|(_, found)| found.id == best.id)
                .map(|(index, _)| *index)
        });
        match (best, ranked.is_empty()) {
            (Some(index), _) => {
                taken.insert(index);
                tied.ties.push((at, index));
            }
            (None, false) => tied.unclear += 1,
            (None, true) => {}
        }
    }
    tied.ties.sort_unstable();
    tied
}

// The payee's words looked for in the entry's line: a line names more than a store.
fn ranked(candidate: &Candidate, entry: &Entry) -> Ranked {
    Ranked {
        id: candidate.id.clone(),
        amount: AmountMatch::Exact,
        days_apart: None,
        payee_similarity: similarity(&candidate.payee, &entry.line),
    }
}

// The order number as a whole token: `1500` is not in a price `1500.00` or in `115004`.
fn is_whole_token(text: &str, order: &str) -> bool {
    text.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '-' || letter == '.'))
        .any(|token| token.trim_matches(['.', '-']) == order)
}
