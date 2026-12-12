use std::collections::HashSet;

fn at(list: &[String], id: &str) -> Option<usize> {
    list.iter().position(|item| item == id)
}

/// Moves `(index into declared, before)` that put the `pinned` rows where the declaration has
/// them; `declared` is its ids in order, `None` where not in `list`. A pinned row follows the
/// nearest declared row before it (or leads the next), and `list` ends as the moves leave it.
/// Rows that are not pinned stay where a person has them.
pub(super) fn place(
    list: &mut Vec<String>,
    declared: &[Option<String>],
    pinned: &HashSet<String>,
) -> Vec<(usize, Option<String>)> {
    let mut moves = Vec::new();
    for (index, id) in declared.iter().enumerate() {
        let Some(id) = id.as_ref().filter(|id| pinned.contains(*id)) else {
            continue;
        };
        let Some(from) = at(list, id) else {
            continue;
        };
        let is_listed = |other: &&String| *other != id && list.contains(*other);
        let before = declared[..index].iter().rev().flatten().find(is_listed);
        let next = declared[index + 1..].iter().flatten().find(is_listed);
        let place = match (before, next) {
            (Some(before), _) => at(list, before).filter(|behind| from < *behind),
            (None, Some(next)) => at(list, next).filter(|ahead| from > *ahead),
            (None, None) => None,
        };
        let Some(place) = place else {
            continue;
        };
        // Behind a later row the removal shifts that row one back; ahead of an earlier one
        // nothing shifts. Either way the row belongs at `place`.
        let moved = list.remove(from);
        list.insert(place, moved);
        moves.push((index, list.get(place + 1).cloned()));
    }
    moves
}
