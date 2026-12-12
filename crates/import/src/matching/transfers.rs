use super::candidates::parse_day;
use super::passes::{MatchKind, Step};
use crate::{Existing, Prepared};
use std::collections::{HashMap, HashSet};

/// Require a mutually unique exact match. A competing manual row or bank report leaves
/// the new transaction available to review, with every existing transfer intact.
pub(super) fn match_peers(
    steps: &mut [Step],
    rows: &[Prepared],
    existing: &[Existing],
    claimed: &mut HashSet<usize>,
    days: u32,
) {
    if !existing
        .iter()
        .any(|row| row.is_transfer && row.imported_id.is_none() && !row.tombstone)
    {
        return;
    }
    let mut by_amount = HashMap::<i64, Vec<_>>::new();
    for (index, row) in existing.iter().enumerate() {
        if row.imported_id.is_none()
            && !row.tombstone
            && !row.is_child
            && !row.reconciled
            && !claimed.contains(&index)
            && let Some(date) = parse_day(&row.date)
        {
            by_amount.entry(row.amount).or_default().push((index, date));
        }
    }
    let mut uses = HashMap::<usize, usize>::new();
    let mut single = Vec::new();
    for (incoming, (step, row)) in steps.iter_mut().zip(rows).enumerate() {
        step.candidates
            .retain(|index| !existing[*index].is_transfer);
        if step.found.is_some() || row.force_add {
            continue;
        }
        let Some(same) = by_amount.get(&step.amount) else {
            continue;
        };
        let choices = same
            .iter()
            .filter(|(_, date)| (step.date - *date).num_days().unsigned_abs() <= u64::from(days))
            .collect::<Vec<_>>();
        for (index, _) in &choices {
            if existing[*index].is_transfer {
                step.transfer_matches = true;
                *uses.entry(*index).or_default() += 1;
            }
        }
        if let [peer] = choices.as_slice()
            && existing[peer.0].is_transfer
        {
            single.push((incoming, peer.0));
        }
    }
    for (incoming, index) in single {
        if uses.get(&index) == Some(&1) {
            claimed.insert(index);
            steps[incoming].found = Some((index, MatchKind::Amount));
        }
    }
}
