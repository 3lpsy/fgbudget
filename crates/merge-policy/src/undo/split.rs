use std::collections::{HashMap, HashSet};

use fgbudget_changes::StoredTransaction;

use super::three_way::{return_identity, three_way};
use crate::{Refusal, Snapshot};

type Rows<'a> = HashMap<&'a str, &'a StoredTransaction>;

/// The parts a merge gave the kept row: deleted again while nobody touched them, else left
/// with the split they belong to. Says whether they stay.
fn settle_given_parts(
    given: &[&StoredTransaction],
    current: &HashMap<String, StoredTransaction>,
    targets: &mut Vec<StoredTransaction>,
) -> bool {
    let is_untouched = given
        .iter()
        .all(|part| current.get(&part.id) == Some(*part));
    if !is_untouched {
        return !given.is_empty();
    }
    targets.extend(given.iter().map(|part| StoredTransaction {
        tombstone: true,
        ..(*part).clone()
    }));
    false
}

/// The rows that split a merge apart: the absorbed transaction back as the snapshot holds it,
/// parts and transfer half included, and the kept one without what the merge gave it.
/// `current` is the snapshot's rows as stored now; a kept field edited since keeps the edit,
/// and a kept row deleted since stays deleted, giving back only the bank's identity.
pub fn undo(
    snapshot: &Snapshot,
    current: &HashMap<String, StoredTransaction>,
) -> Result<Vec<StoredTransaction>, Refusal> {
    let kept_id = snapshot.kept.row.id.as_str();
    let before: Rows = snapshot
        .kept
        .rows()
        .chain(snapshot.absorbed.rows())
        .map(|row| (row.id.as_str(), row))
        .collect();
    let returned: HashSet<&str> = snapshot
        .absorbed
        .rows()
        .map(|row| row.id.as_str())
        .collect();
    let is_locked = |id: &str| current.get(id).is_some_and(|row| row.reconciled);
    if is_locked(kept_id) || returned.iter().any(|id| is_locked(id)) {
        return Err(Refusal::Reconciled);
    }
    // The absorbed side comes back exactly as it was.
    let mut targets: Vec<StoredTransaction> = snapshot.absorbed.rows().cloned().collect();
    let Some(kept_now) = current.get(kept_id) else {
        return Ok(targets);
    };
    let kept_before = &snapshot.kept.row;
    let kept_after = snapshot.after.iter().find(|row| row.id == kept_id);
    let Some(kept_after) = kept_after else {
        return Ok(targets);
    };
    if kept_now.tombstone {
        let mut gone = kept_now.clone();
        if gone.imported_id == kept_after.imported_id {
            gone.imported_id = kept_before.imported_id.clone();
            gone.imported_payee = kept_before.imported_payee.clone();
            gone.raw_synced_data = kept_before.raw_synced_data.clone();
        }
        return_identity(&mut gone, kept_before, &snapshot.absorbed.row);
        targets.push(gone);
        return Ok(targets);
    }
    let is_kept_side = |row: &&StoredTransaction| !returned.contains(row.id.as_str());
    let given: Vec<&StoredTransaction> = snapshot
        .after
        .iter()
        .filter(is_kept_side)
        .filter(|row| !before.contains_key(row.id.as_str()))
        .collect();
    let keeps_parts = settle_given_parts(&given, current, &mut targets);

    let mut kept = three_way(kept_before, kept_after, kept_now);
    return_identity(&mut kept, kept_before, &snapshot.absorbed.row);
    if keeps_parts {
        // Parts edited since the merge stand, and with them the split and its amount.
        kept.is_parent = kept_now.is_parent;
        kept.category = kept_now.category.clone();
        kept.amount = kept_now.amount;
        kept.error = kept_now.error.clone();
    }
    let own_half = kept.transfer_id.clone();
    let mirrored = kept.amount.checked_neg().ok_or(Refusal::Amount)?;
    targets.push(kept);
    for after in snapshot.after.iter().filter(is_kept_side) {
        let id = after.id.as_str();
        let (Some(was), Some(now)) = (before.get(id), current.get(id)) else {
            continue;
        };
        if id == kept_id || now.tombstone {
            continue;
        }
        let mut row = three_way(was, after, now);
        // The kept transfer's other half mirrors whatever amount the kept row ends with.
        if own_half.as_deref() == Some(id) && row.transfer_id.as_deref() == Some(kept_id) {
            row.amount = mirrored;
        }
        targets.push(row);
    }
    Ok(targets)
}
