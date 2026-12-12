use std::collections::HashSet;

use fgbudget_rules::{RuleSet, World};

use super::decision::{Decision, Entry, Plan};
use super::{add, update};
use crate::error::ImportError;
use crate::matching::match_rows;
use crate::options::Options;
use crate::rows::{Batch, Existing};

fn used_payees(entries: &[Entry]) -> HashSet<&str> {
    let mut used = HashSet::new();
    for entry in entries {
        match &entry.decision {
            Decision::Add {
                transaction,
                subtransactions,
                ..
            } => {
                let all = std::iter::once(&**transaction).chain(subtransactions);
                used.extend(all.filter_map(|t| t.payee.value().map(String::as_str)));
            }
            Decision::Update { fields, .. } => used.extend(fields.payee.as_deref()),
            _ => {}
        }
    }
    used
}

/// Upstream's `reconcileTransactions` as a plan: run the rules on each normalized row, pair
/// rows with `existing`, and say what to insert and what to update. Nothing is written; the
/// caller also inserts `world.created_payees`, which upstream's rules create as they run.
pub fn reconcile(
    batch: Batch,
    existing: &[Existing],
    rules: &RuleSet,
    world: &mut World,
    options: &Options,
) -> Result<Plan, ImportError> {
    let mut rows = batch.rows;
    for row in &mut rows {
        row.transaction = rules.run(&row.transaction, world)?.transaction;
    }
    let matches = match_rows(&rows, existing, options)?;

    let mut entries = Vec::with_capacity(rows.len());
    let mut added = 0;
    for (row, found) in rows.into_iter().zip(matches) {
        let source = row.source;
        let decision = match found {
            Some((index, kind)) if !row.force_add => {
                update::decide(&row, &existing[index], kind, options)
            }
            _ => add::decide(row, options, added, world),
        };
        if let Decision::Add {
            subtransactions, ..
        } = &decision
        {
            added += 1 + subtransactions.len();
        }
        entries.push(Entry { source, decision });
    }
    let new_payees = {
        let used = used_payees(&entries);
        batch
            .pending_payees
            .into_iter()
            .filter(|p| used.contains(p.id.as_str()))
            .collect()
    };
    Ok(Plan {
        entries,
        new_payees,
    })
}
