use std::collections::{HashMap, HashSet};

use fgbudget_actual_queries::Category;
use fgbudget_changes::new_id;
use fgbudget_orm::declared_row::Kind;

use super::category_steps::{Slot, name_steps, place_steps};
use super::groups::Groups;
use super::held::{Held, Reason};
use super::names::Names;
use super::record::{Declared, Outcome, applied, is_regrouped};
use super::resolve::{Candidate, Found, Resolver};
use super::state::State;
use crate::Declaration;

fn candidate(category: &Category) -> Candidate<'_> {
    Candidate {
        id: &category.id,
        name: &category.name,
    }
}

/// Categories: adopt, create, and rename, hide, show, move or place the ones whose declared
/// value changed. A key whose group has no row, or whose step would take a name another
/// category holds, is left out whole. Returns the row id of every declared key that has one.
pub(super) fn plan(
    declaration: &Declaration,
    state: &State,
    groups: &Groups,
    resolver: &mut Resolver<'_>,
    out: &mut Outcome,
) -> HashMap<String, String> {
    // Every key is resolved before any step is planned: a row declared in another group is
    // on its way there, and is not a neighbour to keep.
    let mut slots = Vec::new();
    for (group, group_id) in declaration.category_groups.iter().zip(&groups.ids) {
        let of_kind = state
            .groups
            .iter()
            .filter(|g| g.is_income == group.income && !groups.removed.contains(&g.id));
        // A name is looked for in the declared group first, then in the others of its kind.
        let own = of_kind.clone().filter(|g| Some(&g.id) == group_id.as_ref());
        let others = of_kind.filter(|g| Some(&g.id) != group_id.as_ref());
        let rows = own.chain(others).flat_map(|g| &g.categories);
        let candidates: Vec<Candidate<'_>> = rows.map(candidate).collect();
        let mut after = String::new();
        for category in &group.categories {
            // Without its group a category is neither adopted nor made.
            let name = group_id.as_ref().map(|_| category.name.as_str());
            let key = category.key.as_str();
            let found = resolver.resolve(Kind::Category, key, name, &candidates, false, out);
            slots.push(Slot {
                category,
                group_key: &group.key,
                group_id: group_id.as_deref(),
                after: std::mem::replace(&mut after, category.key.clone()),
                found,
                new_id: new_id(),
            });
        }
    }

    let mut held: HashMap<String, Reason> = HashMap::new();
    for slot in &slots {
        let waits_for_group = match &slot.found {
            Found::Absent => true,
            Found::Row(record) => is_regrouped(record, slot.group_key),
            Found::Removed => false,
        };
        if waits_for_group && slot.group_id.is_none() {
            held.insert(slot.category.key.clone(), Reason::GroupMissing);
        }
    }
    let mut names = Names::default();
    let listed = state
        .groups
        .iter()
        .filter(|g| !groups.removed.contains(&g.id));
    for category in listed.flat_map(|g| &g.categories) {
        names.hold(&category.id, &category.group, &category.name);
    }
    let steps = loop {
        let blocked: HashSet<&str> = held.keys().map(String::as_str).collect();
        let steps = name_steps(&slots, state, &blocked);
        let Some(key) = names.clone().first_clash(&steps) else {
            break steps;
        };
        if held.insert(key, Reason::NameTaken).is_some() {
            break steps;
        }
    };
    let blocked: HashSet<&str> = held.keys().map(String::as_str).collect();
    let places = place_steps(&slots, state, &steps, &blocked);
    out.actions.extend(steps);
    out.actions.extend(places);

    let mut by_key = HashMap::new();
    for slot in &slots {
        let key = slot.category.key.as_str();
        let reason = held.get(key).copied();
        if let Some(reason) = reason {
            out.held.push(Held {
                kind: Kind::Category,
                key: key.to_owned(),
                reason,
            });
        }
        let declared = Declared {
            name: slot.category.name.clone(),
            group: Some(slot.group_key.to_owned()),
            after: Some(slot.after.clone()),
            hidden: slot.category.hidden,
            ..Declared::default()
        };
        match &slot.found {
            Found::Row(record) => {
                by_key.insert(key.to_owned(), record.row_id.clone());
                // A held row keeps its record, so the next run tries again.
                let record = match reason {
                    Some(_) => record.clone(),
                    None => applied(record, declared),
                };
                out.records.push(record);
            }
            Found::Absent if reason.is_none() => {
                by_key.insert(key.to_owned(), slot.new_id.clone());
                let record = resolver.record(Kind::Category, key, &slot.new_id);
                out.records.push(applied(&record, declared));
            }
            _ => {}
        }
    }
    by_key
}
