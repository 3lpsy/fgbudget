use std::collections::HashSet;

use fgbudget_actual_queries::Category;

use super::action::Action;
use super::place::place;
use super::record::{is_recorded, is_regrouped, is_renamed, is_replaced};
use super::renames::{Rename, order};
use super::resolve::Found;
use super::state::State;
use crate::DeclaredCategory;

/// One declared category and what it has in the budget.
pub(super) struct Slot<'a> {
    pub category: &'a DeclaredCategory,
    pub group_key: &'a str,
    /// The row of its declared group, when that has one.
    pub group_id: Option<&'a str>,
    /// The key declared before it in its group; empty for the first.
    pub after: String,
    pub found: Found,
    /// The id of the row to make when it has none.
    pub new_id: String,
}

fn live<'a>(state: &'a State, id: &str) -> Option<&'a Category> {
    state.categories().find(|row| row.id == id)
}

/// The steps that write a name, a visibility or a group, for every key not in `blocked`:
/// renames in an order clients accept, each where the row still is, then visibility, moves
/// into the declared group and new categories, which may take a name that was given up. A
/// new category goes first in its group, so they are created last to first.
pub(super) fn name_steps(
    slots: &[Slot<'_>],
    state: &State,
    blocked: &HashSet<&str>,
) -> Vec<Action> {
    let (mut renames, mut shown) = (Vec::new(), Vec::new());
    let (mut moves, mut creates) = (Vec::new(), Vec::new());
    for slot in slots {
        let (key, name) = (slot.category.key.clone(), slot.category.name.clone());
        if blocked.contains(key.as_str()) {
            continue;
        }
        let record = match &slot.found {
            Found::Row(record) => record,
            Found::Absent => {
                if let Some(group) = slot.group_id {
                    creates.push(Action::CreateCategory {
                        key,
                        id: slot.new_id.clone(),
                        group: group.to_owned(),
                        name,
                        hidden: slot.category.hidden.unwrap_or(false),
                    });
                }
                continue;
            }
            Found::Removed => continue,
        };
        let Some(row) = live(state, &record.row_id) else {
            continue;
        };
        let id = row.id.clone();
        if is_renamed(record, &name) && row.name != name {
            renames.push(Rename {
                key: key.clone(),
                id: id.clone(),
                from: row.name.clone(),
                to: name,
                domain: row.group.clone(),
            });
        }
        let declared = slot.category.hidden;
        let is_changed = is_recorded(record) && record.applied_hidden != declared;
        if let Some(hidden) = declared.filter(|hidden| is_changed && *hidden != row.hidden) {
            let (key, id) = (key.clone(), id.clone());
            shown.push(Action::SetCategoryHidden { key, id, hidden });
        }
        let group = slot.group_id.filter(|group| row.group != *group);
        if let Some(group) = group.filter(|_| is_regrouped(record, slot.group_key)) {
            let group = group.to_owned();
            moves.push(Action::MoveCategory { key, id, group });
        }
    }
    let renames = order(&renames).into_iter();
    let mut actions: Vec<Action> = renames
        .map(|(key, id, name)| Action::RenameCategory { key, id, name })
        .collect();
    actions.append(&mut shown);
    actions.append(&mut moves);
    actions.extend(creates.into_iter().rev());
    actions
}

/// The reorders that put new, arriving and newly placed categories where their group
/// declares them, given the steps planned before. Rows a person arranged stay.
pub(super) fn place_steps(
    slots: &[Slot<'_>],
    state: &State,
    steps: &[Action],
    blocked: &HashSet<&str>,
) -> Vec<Action> {
    let moving: HashSet<&str> = steps
        .iter()
        .filter_map(|step| match step {
            Action::MoveCategory { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    // The declared categories of each group that has a row, in declared order.
    let mut by_group: Vec<(&str, Vec<&Slot<'_>>)> = Vec::new();
    for slot in slots {
        let Some(group) = slot.group_id else {
            continue;
        };
        match by_group.iter_mut().find(|(id, _)| *id == group) {
            Some((_, members)) => members.push(slot),
            None => by_group.push((group, vec![slot])),
        }
    }
    let mut actions = Vec::new();
    for (group, members) in by_group {
        let (mut wanted, mut pinned) = (Vec::new(), HashSet::new());
        let (mut new, mut arriving) = (Vec::new(), Vec::new());
        for slot in &members {
            let is_blocked = blocked.contains(slot.category.key.as_str());
            wanted.push(match &slot.found {
                Found::Row(record) => {
                    let id = &record.row_id;
                    let is_arriving = moving.contains(id.as_str());
                    let is_here = live(state, id).is_some_and(|row| row.group == group);
                    if is_arriving {
                        arriving.push(id.clone());
                    }
                    if is_arriving || (!is_blocked && is_replaced(record, &slot.after)) {
                        pinned.insert(id.clone());
                    }
                    (is_arriving || is_here).then(|| id.clone())
                }
                Found::Absent if !is_blocked => {
                    new.push(slot.new_id.clone());
                    pinned.insert(slot.new_id.clone());
                    Some(slot.new_id.clone())
                }
                _ => None,
            });
        }
        // New rows lead the group, a row on its way out is no neighbour, arrivals come last.
        let here = state.group(group).into_iter().flat_map(|g| &g.categories);
        let staying = here.filter(|row| !moving.contains(row.id.as_str()));
        let mut list: Vec<String> = new;
        list.extend(staying.map(|row| row.id.clone()));
        list.append(&mut arriving);
        for (at, before) in place(&mut list, &wanted, &pinned) {
            if let Some(id) = wanted[at].clone() {
                actions.push(Action::ReorderCategory {
                    key: members[at].category.key.clone(),
                    id,
                    group: group.to_owned(),
                    before,
                });
            }
        }
    }
    actions
}
