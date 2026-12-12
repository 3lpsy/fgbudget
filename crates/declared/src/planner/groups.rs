use std::collections::HashSet;

use fgbudget_changes::new_id;
use fgbudget_orm::declared_row::Kind;

use super::action::{Action, Row};
use super::held::{Held, Reason};
use super::names::Names;
use super::place::place;
use super::record::{Declared, Outcome, applied, is_renamed, is_replaced};
use super::renames::{Rename, order};
use super::resolve::{Candidate, Found, Resolver};
use super::state::State;
use crate::{Declaration, DeclaredGroup};

/// Where the declared groups ended up.
pub(super) struct Groups {
    /// The row of each declared group, in declared order; a new group has its id already,
    /// and one a person deleted or whose name is taken has none.
    pub ids: Vec<Option<String>>,
    /// Default groups the plan removes: their categories are nobody's to adopt.
    pub removed: HashSet<String>,
}

/// One declared group and what it has in the budget.
struct Slot<'a> {
    group: &'a DeclaredGroup,
    found: Found,
    /// The id of the row to make when it has none.
    new_id: String,
    /// The key declared before it among the groups of its kind; empty for the first.
    after: String,
}

/// Groups: adopt, remove a pristine budget's unclaimed defaults, create, and rename or
/// place the ones whose declared name or place changed. A step that would take a name
/// another group holds is left out with everything else of its key.
pub(super) fn plan(
    declaration: &Declaration,
    state: &State,
    resolver: &mut Resolver<'_>,
    out: &mut Outcome,
) -> Groups {
    let mut slots = Vec::with_capacity(declaration.category_groups.len());
    let mut last = [String::new(), String::new()];
    for group in &declaration.category_groups {
        let of_kind = state.groups.iter().filter(|g| g.is_income == group.income);
        let candidates: Vec<Candidate<'_>> = of_kind
            .map(|g| Candidate {
                id: &g.id,
                name: &g.name,
            })
            .collect();
        let (key, name) = (group.key.as_str(), Some(group.name.as_str()));
        let found = resolver.resolve(Kind::Group, key, name, &candidates, group.income, out);
        let after = std::mem::replace(&mut last[usize::from(group.income)], group.key.clone());
        slots.push(Slot {
            group,
            found,
            new_id: new_id(),
            after,
        });
    }
    let removed = defaults_to_remove(declaration, state, &slots);

    let mut names = Names::default();
    for group in &state.groups {
        names.hold(&group.id, "", &group.name);
    }
    let mut blocked = HashSet::new();
    let steps = loop {
        let steps = name_steps(&slots, state, &removed, &blocked);
        let Some(key) = names.clone().first_clash(&steps) else {
            break steps;
        };
        if !blocked.insert(key) {
            break steps;
        }
    };
    out.actions.extend(steps);

    let (mut ids, mut created, mut pinned) = (Vec::new(), Vec::new(), HashSet::new());
    for slot in &slots {
        let key = slot.group.key.as_str();
        let is_blocked = blocked.contains(key);
        if is_blocked {
            out.held.push(Held {
                kind: Kind::Group,
                key: key.to_owned(),
                reason: Reason::NameTaken,
            });
        }
        let declared = Declared {
            name: slot.group.name.clone(),
            after: Some(slot.after.clone()),
            ..Declared::default()
        };
        ids.push(match &slot.found {
            // A blocked row keeps its record, so the next run tries again.
            Found::Row(record) if is_blocked => {
                out.records.push(record.clone());
                Some(record.row_id.clone())
            }
            Found::Row(record) => {
                if is_replaced(record, &slot.after) {
                    pinned.insert(record.row_id.clone());
                }
                out.records.push(applied(record, declared));
                Some(record.row_id.clone())
            }
            Found::Absent if !is_blocked => {
                let record = resolver.record(Kind::Group, key, &slot.new_id);
                out.records.push(applied(&record, declared));
                created.push((slot.new_id.clone(), slot.group.income));
                pinned.insert(slot.new_id.clone());
                Some(slot.new_id.clone())
            }
            _ => None,
        });
    }

    for is_income in [false, true] {
        let kept = state.groups.iter().filter(|g| g.is_income == is_income);
        let kept = kept
            .filter(|g| !removed.contains(&g.id))
            .map(|g| g.id.clone());
        // A new group goes after every live one.
        let new = created.iter().filter(|(_, income)| *income == is_income);
        let mut list: Vec<String> = kept.chain(new.map(|(id, _)| id.clone())).collect();
        let of_kind = slots.iter().zip(&ids);
        let of_kind: Vec<(&Slot<'_>, &Option<String>)> = of_kind
            .filter(|(slot, _)| slot.group.income == is_income)
            .collect();
        let wanted: Vec<Option<String>> = of_kind.iter().map(|(_, id)| (*id).clone()).collect();
        for (at, before) in place(&mut list, &wanted, &pinned) {
            if let Some(id) = wanted[at].clone() {
                let key = of_kind[at].0.group.key.clone();
                out.actions.push(Action::MoveGroup { key, id, before });
            }
        }
    }
    Groups { ids, removed }
}

/// The steps that write a name: the default groups going, renames in an order clients
/// accept, then the new groups, which may take a name that was given up.
fn name_steps(
    slots: &[Slot<'_>],
    state: &State,
    removed: &HashSet<String>,
    blocked: &HashSet<String>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    if !removed.is_empty() {
        let groups = state.groups.iter().filter(|g| removed.contains(&g.id));
        let groups = groups.map(|g| Row {
            id: g.id.clone(),
            name: g.name.clone(),
        });
        actions.push(Action::RemoveDefaultGroups {
            groups: groups.collect(),
        });
    }
    let (mut renames, mut creates) = (Vec::new(), Vec::new());
    for slot in slots {
        let (key, name) = (slot.group.key.clone(), slot.group.name.clone());
        if blocked.contains(&key) {
            continue;
        }
        match &slot.found {
            Found::Row(record) => {
                let row = state.group(&record.row_id);
                let row = row.filter(|row| is_renamed(record, &name) && row.name != name);
                if let Some(row) = row {
                    renames.push(Rename {
                        key,
                        id: row.id.clone(),
                        from: row.name.clone(),
                        to: name,
                        domain: String::new(),
                    });
                }
            }
            Found::Absent => creates.push(Action::CreateGroup {
                key,
                id: slot.new_id.clone(),
                name,
                is_income: slot.group.income,
            }),
            Found::Removed => {}
        }
    }
    let renames = order(&renames).into_iter();
    actions.extend(renames.map(|(key, id, name)| Action::RenameGroup { key, id, name }));
    actions.append(&mut creates);
    actions
}

/// The expense groups of a budget nobody has written to, which no declared group took: what
/// every new budget file starts with. The income group stays; clients need one.
fn defaults_to_remove(
    declaration: &Declaration,
    state: &State,
    slots: &[Slot<'_>],
) -> HashSet<String> {
    let declares_expenses = declaration.category_groups.iter().any(|g| !g.income);
    if !state.is_pristine || !declares_expenses {
        return HashSet::new();
    }
    let taken: HashSet<&str> = slots
        .iter()
        .filter_map(|slot| match &slot.found {
            Found::Row(record) => Some(record.row_id.as_str()),
            _ => None,
        })
        .collect();
    let unclaimed = state
        .groups
        .iter()
        .filter(|g| !g.is_income && !taken.contains(g.id.as_str()));
    unclaimed.map(|g| g.id.clone()).collect()
}
