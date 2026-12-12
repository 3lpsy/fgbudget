use fgbudget_handlers::lookup::Lookup;

use super::{
    convert::{action_json, condition_data, condition_json, resolved_action},
    data::{AND, OR, internal},
};
use fgbudget_rules::{Item, RuleSpec};
use fgbudget_wire::{ActionField, ConditionField, ConditionOp, RuleMatch, RuleStoreData};
use fgbudget_wire_meta::ApiError;

fn ensure_known(data: &RuleStoreData, lookup: &Lookup) -> Result<(), ApiError> {
    for condition in &data.conditions {
        let is_known = match condition.field {
            ConditionField::Payee
                if matches!(condition.op, ConditionOp::Is | ConditionOp::IsNot) =>
            {
                lookup.payees.contains_key(&condition.value)
            }
            ConditionField::Account
                if matches!(condition.op, ConditionOp::Is | ConditionOp::IsNot) =>
            {
                lookup.accounts.contains_key(&condition.value)
            }
            _ => true,
        };
        if !is_known {
            return Err(ApiError::not_found(
                "A condition names nothing in the budget",
            ));
        }
    }
    for action in &data.actions {
        let is_known = match action.field {
            ActionField::TransferAccount => lookup
                .accounts
                .get(&action.value)
                .is_some_and(|a| !a.closed),
            ActionField::Category => lookup.categories.contains_key(&action.value),
            ActionField::Payee => lookup.payees.get(&action.value).is_some_and(|payee| {
                payee.transfer_account.as_ref().is_none_or(|id| {
                    lookup
                        .accounts
                        .get(id)
                        .is_some_and(|account| !account.closed)
                })
            }),
            _ => true,
        };
        if !is_known {
            return Err(ApiError::not_found("An action names nothing in the budget"));
        }
    }
    Ok(())
}

// Reserve unchanged rows first: moving a repeated predicate must move its client extensions with it.
fn edited_items<T: PartialEq>(
    old: &[Item],
    entered: &[T],
    read: impl Fn(&Item) -> Option<T>,
    encode: impl Fn(&T) -> Result<serde_json::Value, ApiError>,
    related: impl Fn(&T, &T) -> bool,
) -> Result<Vec<Item>, ApiError> {
    let mut remaining: Vec<_> = old
        .iter()
        .filter_map(|item| Some((read(item)?, item)))
        .collect();
    let exact: Vec<_> = entered
        .iter()
        .map(|new| {
            let i = remaining.iter().position(|(old, _)| old == new)?;
            Some(remaining.remove(i).1)
        })
        .collect();
    entered
        .iter()
        .zip(exact)
        .map(|(new, exact)| {
            let json = encode(new)?;
            if let Some(item) = exact {
                return Ok(item.clone());
            }
            let Some(i) = remaining.iter().position(|(old, _)| related(old, new)) else {
                return Item::new(json).map_err(internal);
            };
            let mut stored = remaining.remove(i).1.json().clone();
            for key in ["op", "type", "value"] {
                stored[key] = json[key].clone();
            }
            Item::new(stored).map_err(internal)
        })
        .collect()
}

/// The rule to store for what was entered. An item of `old` that says the same thing is kept
/// as stored, so keys this server does not know survive an edit.
pub(crate) fn entered_spec(
    id: &str,
    data: &RuleStoreData,
    old: Option<&RuleSpec>,
    lookup: &Lookup,
) -> Result<RuleSpec, ApiError> {
    ensure_known(data, lookup)?;
    let conditions = edited_items(
        old.map_or(&[], |s| s.conditions.as_slice()),
        &data.conditions,
        condition_data,
        condition_json,
        |a, b| a.field == b.field && a.op == b.op,
    )?;
    let actions = edited_items(
        old.map_or(&[], |s| s.actions.as_slice()),
        &data.actions,
        |item| resolved_action(item, lookup),
        |action| action_json(action, lookup),
        |a, b| a.field == b.field,
    )?;
    let op = if data.r#match == RuleMatch::Any {
        OR
    } else {
        AND
    };
    Ok(RuleSpec {
        id: id.to_owned(),
        stage: old.and_then(|old| old.stage.clone()),
        conditions_op: Some(op.to_owned()),
        conditions,
        actions,
    })
}
