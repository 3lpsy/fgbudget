use fgbudget_rules::{Slot, World};

use crate::rows::NewPayee;

/// Upstream's `resolvePayee`: a row without a payee id takes the payee its name belongs to,
/// first among the ones this batch is about to create, then among the stored ones.
pub(crate) fn resolve(
    payee: &Slot<String>,
    name: Option<&str>,
    pending: &mut Vec<NewPayee>,
    world: &mut World,
) -> Slot<String> {
    let Some(name) = name.filter(|name| !name.is_empty() && payee.value().is_none()) else {
        return payee.clone();
    };
    let key = name.to_lowercase();
    if let Some(known) = pending.iter().find(|p| p.name.to_lowercase() == key) {
        return Slot::Value(known.id.clone());
    }
    if let Some(id) = world.payee_ids_by_name.get(&key) {
        return Slot::Value(id.clone());
    }
    let id = world.new_id();
    pending.push(NewPayee {
        id: id.clone(),
        name: name.to_owned(),
    });
    Slot::Value(id)
}
