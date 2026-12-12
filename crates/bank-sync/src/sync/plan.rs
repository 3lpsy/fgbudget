use std::collections::{HashMap, HashSet};

use fgbudget_changes::new_id;
use fgbudget_import::{
    BankOptions, BankRow, Decision, Existing, HeldMatch, ImportError, Options, normalize_bank,
    reconcile,
};
use fgbudget_rules::{Mappings, World};

use super::build::{Add, Edit, Live, added, edited};
use super::holds::{Covered, Retired, dropped, is_dropped};
use super::join::{Join, is_first_join, joined};
use super::load::Loaded;
use super::near::{NearMiss, closest, repeats};
use super::schedules::{assign, match_rules};
use super::skips::{SkipReason, Skips};
use crate::Settings;

/// An import decided and turned into what the change builders take. Plain data.
#[derive(Default)]
pub(crate) struct Planned {
    /// Payees to create first, as `(id, name)`.
    pub payees: Vec<(String, String)>,
    pub adds: Vec<Add>,
    pub edits: Vec<Edit>,
    /// First matches of a bank row to a transaction no bank reported: merged, and recorded.
    pub joins: Vec<Join>,
    pub unchanged: u32,
    pub skipped: Skips,
    pub near_misses: Vec<NearMiss>,
    /// Hand-entered transactions that repeat an earlier import, whatever this plan writes.
    pub repeats: Vec<NearMiss>,
    /// Holds the bank no longer reports, to delete.
    pub retired: Vec<Retired>,
}

fn world(loaded: &Loaded, account: &str) -> World {
    let mut world = World::new(new_id);
    let open: HashSet<&str> = loaded
        .context
        .open_accounts
        .iter()
        .map(String::as_str)
        .collect();
    for payee in &loaded.context.payees {
        if payee
            .transfer_account
            .as_deref()
            .is_some_and(|to| !payee.is_live || to == account || !open.contains(to))
        {
            world.unavailable_transfer_payees.insert(payee.id.clone());
        }
        world
            .payee_names
            .insert(payee.id.clone(), payee.name.clone());
        if payee.is_live && !payee.name.is_empty() {
            let name = payee.name.to_lowercase();
            world
                .payee_ids_by_name
                .entry(name)
                .or_insert_with(|| payee.id.clone());
        }
    }
    world.category_groups = loaded.context.categories.iter().cloned().collect();
    world.accounts_offbudget = loaded.context.accounts.iter().cloned().collect();
    world.schedule_rules = loaded.context.schedules.iter().cloned().collect();
    world
}

/// Upstream's bank import for one account, decided and not yet written: normalize, run the
/// rules, match (with fgbudget's manual pass), then say what to add and what to change.
/// A deleted transaction stays deleted: its imported id is matched and nothing is added.
pub(crate) fn plan(
    loaded: &Loaded,
    account: &str,
    rows: &[BankRow],
    settings: &Settings,
    (today, covered): (fgbudget_actual_queries::Date, Option<Covered<'_>>),
) -> Result<Planned, ImportError> {
    let mut world = world(loaded, account);
    let mappings: Mappings = loaded.context.mappings.iter().cloned().collect();
    let today = today.to_string();
    let rules = super::linked_rules::rules(loaded, &mappings, &today);
    let candidates = match_rules(loaded, &mappings);
    let offbudget = world.accounts_offbudget.get(account).copied();
    let live_categories: HashSet<String> = loaded.context.live_categories.iter().cloned().collect();
    let bank = BankOptions {
        import_pending: settings.include_pending,
        import_notes: true,
    };
    let options = Options {
        reimport_deleted: false,
        manual_match: Some(settings.manual_match),
        transfer_days: Some(settings.transfer_days),
        settle_pending: true,
        held_match: Some(HeldMatch {
            tolerance_bps: settings.duplicate_percent.saturating_mul(100),
            days: settings.duplicate_days,
        }),
        ..Options::default()
    };
    let batch = normalize_bank(rows, account, &bank, &live_categories, &mut world)?;
    let plan = reconcile(batch, &loaded.existing, &rules, &mut world, &options)?;

    let mut planned = Planned::default();
    let mut payees: HashSet<String> = loaded
        .context
        .payees
        .iter()
        .filter(|payee| payee.is_live)
        .map(|payee| payee.id.clone())
        .collect();
    let made = plan
        .new_payees
        .into_iter()
        .map(|payee| (payee.id, payee.name));
    for (id, name) in made.chain(world.created_payees.drain(..)) {
        if payees.insert(id.clone()) {
            planned.payees.push((id, name));
        }
    }
    let live = Live {
        payees,
        categories: live_categories,
        schedules: loaded
            .schedules
            .iter()
            .filter(|schedule| !schedule.is_completed && !loaded.inactive.contains(&schedule.id))
            .map(|schedule| schedule.id.clone())
            .collect(),
    };
    let stored: HashMap<&str, &Existing> = loaded
        .existing
        .iter()
        .map(|row| (row.id.as_str(), row))
        .collect();
    let mut taken: HashSet<String> = plan
        .entries
        .iter()
        .filter_map(|entry| match &entry.decision {
            Decision::Update { id, .. }
            | Decision::Unchanged { id, .. }
            | Decision::Locked { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    for entry in plan.entries {
        match entry.decision {
            Decision::Add {
                mut transaction,
                subtransactions,
                imported_id,
                raw_synced_data,
                ..
            } => {
                assign(&mut transaction, &candidates, offbudget);
                let Some(new) = added(&transaction, &subtransactions, imported_id, account, &live)
                else {
                    planned.skipped.add(SkipReason::Unusable, 1);
                    continue;
                };
                let date = new.date.to_string();
                if let Some(near) = closest(new.amount, &date, &loaded.existing, &taken, settings) {
                    taken.insert(near.id.clone());
                    planned.near_misses.push(NearMiss {
                        bank_transaction: new.id.clone(),
                        entered_transaction: near.id.clone(),
                        is_transfer: false,
                    });
                }
                planned.adds.push(Add {
                    new,
                    raw_synced_data,
                });
            }
            Decision::Update {
                id, fields, booked, ..
            } => match stored.get(id.as_str()) {
                // A deleted transaction stays deleted, and as it was when it was deleted.
                Some(stored) if stored.tombstone && !is_dropped(stored) => {
                    planned.skipped.add(SkipReason::Deleted, 1)
                }
                Some(stored) => {
                    let reported = rows.get(entry.source);
                    let bank = reported.filter(|bank| is_first_join(stored, bank));
                    let join =
                        bank.and_then(|bank| joined(fields.clone(), stored, bank, account, &live));
                    if let Some(join) = join {
                        planned.joins.push(join);
                        continue;
                    }
                    let mut edit = edited(fields, stored, &live);
                    if loaded.unlinked_holds.contains(&id)
                        && let Some(mut charge) = booked
                    {
                        assign(&mut charge, &candidates, offbudget);
                        edit.schedule = charge
                            .schedule
                            .value()
                            .filter(|id| live.schedules.contains(*id))
                            .cloned();
                    }
                    if stored.tombstone {
                        edit = edit.revived(reported.map(|bank| bank.raw_synced_data.clone()));
                    }
                    // A match that brings nothing new is not written at every sync.
                    if edit.is_empty() {
                        planned.unchanged += 1;
                    } else {
                        planned.edits.push(edit);
                    }
                }
                None => planned.skipped.add(SkipReason::Unusable, 1),
            },
            Decision::Unchanged { id, .. } => {
                let reported = rows.get(entry.source);
                match stored.get(id.as_str()).filter(|stored| is_dropped(stored)) {
                    Some(stored) => {
                        let raw = reported.map(|bank| bank.raw_synced_data.clone());
                        planned.edits.push(Edit::revival(&stored.id, raw));
                    }
                    None => planned.unchanged += 1,
                }
            }
            Decision::Locked { .. } => planned.skipped.add(SkipReason::Locked, 1),
            Decision::Dropped => planned.skipped.add(SkipReason::Dropped, 1),
        }
    }
    planned.repeats = repeats(&loaded.existing, &taken, rows, settings);
    let today = chrono::NaiveDate::parse_from_str(&today, "%Y-%m-%d").ok();
    if let (Some(covered), Some(today)) = (covered, today) {
        planned.retired = dropped(&loaded.existing, &taken, covered, today);
    }
    Ok(planned)
}
