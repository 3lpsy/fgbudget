use std::collections::HashMap;

use fgbudget_changes::StoredTransaction;

use crate::undo::three_way;
use crate::{Refusal, Snapshot};

/// Takes a linked transfer apart: every row to store so that both halves are plain rows
/// again. `current` is each row of the snapshot as stored now. A field the link wrote goes
/// back to what it held before unless it was edited since: the later edit stays. The first
/// half stays deleted when it was deleted since; the second comes back as it was.
pub fn unlink(
    snapshot: &Snapshot,
    current: &HashMap<String, StoredTransaction>,
) -> Result<Vec<StoredTransaction>, Refusal> {
    let halves = [&snapshot.kept.row, &snapshot.absorbed.row];
    let is_locked =
        |row: &&StoredTransaction| current.get(&row.id).is_some_and(|now| now.reconciled);
    if halves.iter().any(is_locked) {
        return Err(Refusal::Reconciled);
    }
    let mut targets = Vec::new();
    for (index, before) in halves.into_iter().enumerate() {
        let after = snapshot.after.iter().find(|row| row.id == before.id);
        let (Some(after), Some(now)) = (after, current.get(&before.id)) else {
            continue;
        };
        let row = match (now.tombstone, index) {
            (false, _) => three_way(before, after, now),
            (true, 0) => StoredTransaction {
                transfer_id: now
                    .transfer_id
                    .clone()
                    .filter(|_| now.transfer_id != after.transfer_id),
                ..now.clone()
            },
            (true, _) => before.clone(),
        };
        let mut row = row;
        if index == 1 && snapshot.absorbed_is_virtual && now.imported_id.is_none() {
            row.tombstone = true;
        }
        targets.push(row);
    }
    Ok(targets)
}
