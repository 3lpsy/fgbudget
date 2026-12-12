use serde_json::Value;

use super::outcome::SkipReason;
use crate::compile::{Action, ActionKind, Dynamic, SplitMethod};
use crate::model::Field;
use crate::{Slot, Transaction, World};

fn text(value: &Value) -> Result<Slot<String>, SkipReason> {
    match value {
        Value::Null => Ok(Slot::Null),
        Value::String(text) => Ok(Slot::Value(text.clone())),
        _ => Err(SkipReason::ValueType),
    }
}

fn flag(value: &Value) -> Result<Slot<bool>, SkipReason> {
    match value {
        Value::Null => Ok(Slot::Null),
        Value::Bool(flag) => Ok(Slot::Value(*flag)),
        _ => Err(SkipReason::ValueType),
    }
}

fn amount(value: &Value) -> Result<Slot<i64>, SkipReason> {
    match value {
        Value::Null => Ok(Slot::Null),
        _ => value.as_i64().map(Slot::Value).ok_or(SkipReason::ValueType),
    }
}

fn set(t: &mut Transaction, field: Field, value: &Value) -> Result<(), SkipReason> {
    match field {
        Field::ImportedPayee => t.imported_payee = text(value)?,
        Field::Payee => t.payee = text(value)?,
        Field::PayeeName => {
            t.payee_name = text(value)?;
            // The marker upstream resolves to a payee id once the rule has finished.
            t.payee = Slot::Value("new".to_owned());
        }
        Field::Date => t.date = text(value)?,
        Field::Notes => t.notes = text(value)?,
        Field::Amount => t.amount = amount(value)?,
        Field::Category => t.category = text(value)?,
        Field::CategoryGroup => t.category_group = text(value)?,
        Field::Account => t.account = text(value)?,
        Field::Cleared => t.cleared = flag(value)?,
        Field::Reconciled => t.reconciled = flag(value)?,
        Field::Transfer => t.transfer = flag(value)?,
        Field::Parent => t.parent = flag(value)?,
        Field::Saved => return Err(SkipReason::ValueType),
    }
    Ok(())
}

fn join_notes(t: &mut Transaction, value: &Value, prepend: bool) -> Result<(), SkipReason> {
    let added = value.as_str().ok_or(SkipReason::ValueType)?;
    t.notes = Slot::Value(match t.notes.truthy() {
        Some(notes) if prepend => format!("{added}{notes}"),
        Some(notes) => format!("{notes}{added}"),
        None => added.to_owned(),
    });
    Ok(())
}

impl Action {
    /// Upstream's `Action.exec` on a transaction or on one split of it.
    pub(crate) fn exec(&self, t: &mut Transaction, world: &World) -> Result<(), SkipReason> {
        match &self.kind {
            ActionKind::Set {
                dynamic: Some(Dynamic::Formula),
                ..
            } => Err(SkipReason::Formula),
            ActionKind::Set {
                dynamic: Some(Dynamic::Template),
                ..
            } => Err(SkipReason::Template),
            ActionKind::Set {
                field: Field::Payee,
                value,
                dynamic: None,
            } if value
                .as_str()
                .is_some_and(|id| world.unavailable_transfer_payees.contains(id)) =>
            {
                Err(SkipReason::UnavailableTransfer)
            }
            ActionKind::Set {
                field,
                value,
                dynamic: None,
            } => set(t, *field, value),
            ActionKind::SetSplitAmount {
                method: SplitMethod::FixedAmount,
                value,
            } => {
                t.amount = amount(value)?;
                Ok(())
            }
            ActionKind::SetSplitAmount {
                method: SplitMethod::Formula,
                ..
            } => Err(SkipReason::Formula),
            // Percent and remainder splits are sized after every action has run.
            ActionKind::SetSplitAmount { .. } => Ok(()),
            ActionKind::LinkSchedule { value } => {
                t.schedule = text(value)?;
                Ok(())
            }
            ActionKind::PrependNotes { value } => join_notes(t, value, true),
            ActionKind::AppendNotes { value } => join_notes(t, value, false),
            ActionKind::DeleteTransaction => {
                t.tombstone = true;
                Ok(())
            }
        }
    }
}
