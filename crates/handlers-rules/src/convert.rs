use fgbudget_rules::{Field, Item, PlainAction, PlainCondition, PlainOp};
use fgbudget_wire::{ActionData, ActionField, ConditionData, ConditionField, ConditionOp};
use fgbudget_wire_meta::ApiError;
use serde_json::{Value, json};

use fgbudget_handlers::lookup::Lookup;

fn plain_field(condition: &ConditionData) -> Field {
    match condition.field {
        ConditionField::Payee if plain_op(condition.op).is_text_match() => Field::PayeeName,
        ConditionField::Payee => Field::Payee,
        ConditionField::ImportedPayee => Field::ImportedPayee,
        ConditionField::Account => Field::Account,
        ConditionField::ScheduledDate => Field::Date,
        ConditionField::Amount => Field::Amount,
        ConditionField::Notes => Field::Notes,
    }
}

fn plain_op(op: ConditionOp) -> PlainOp {
    match op {
        ConditionOp::Is => PlainOp::Is,
        ConditionOp::IsApprox => PlainOp::IsApprox,
        ConditionOp::IsNot => PlainOp::IsNot,
        ConditionOp::Contains => PlainOp::Contains,
        ConditionOp::DoesNotContain => PlainOp::DoesNotContain,
        ConditionOp::StartsWith => PlainOp::StartsWith,
        ConditionOp::EndsWith => PlainOp::EndsWith,
        ConditionOp::IsBetween => PlainOp::IsBetween,
        ConditionOp::GreaterThan => PlainOp::GreaterThan,
        ConditionOp::LessThan => PlainOp::LessThan,
    }
}

/// A stored condition in the API's words, or none when it says something the API cannot.
pub(crate) fn condition_data(item: &Item) -> Option<ConditionData> {
    let plain = PlainCondition::read(item)?;
    let field = match plain.field {
        Field::Payee | Field::PayeeName => ConditionField::Payee,
        Field::ImportedPayee => ConditionField::ImportedPayee,
        Field::Account => ConditionField::Account,
        Field::Amount => ConditionField::Amount,
        Field::Notes => ConditionField::Notes,
        _ => return None,
    };
    let op = match plain.op {
        PlainOp::Is => ConditionOp::Is,
        PlainOp::IsApprox => ConditionOp::IsApprox,
        PlainOp::IsNot => ConditionOp::IsNot,
        PlainOp::Contains => ConditionOp::Contains,
        PlainOp::DoesNotContain => ConditionOp::DoesNotContain,
        PlainOp::StartsWith => ConditionOp::StartsWith,
        PlainOp::EndsWith => ConditionOp::EndsWith,
        PlainOp::IsBetween => ConditionOp::IsBetween,
        PlainOp::GreaterThan => ConditionOp::GreaterThan,
        PlainOp::LessThan => ConditionOp::LessThan,
    };
    let value = plain.value;
    Some(ConditionData {
        field,
        op,
        value,
        value_to: plain.value_to,
    })
}

/// A condition as upstream stores it, under the `transactions` column names.
pub(crate) fn condition_json(condition: &ConditionData) -> Result<Value, ApiError> {
    let field = plain_field(condition);
    let op = plain_op(condition.op);
    if !op.is_allowed(field) {
        return Err(ApiError::invalid("This field cannot be compared that way"));
    }
    if op != PlainOp::IsBetween && condition.value_to.is_some() {
        return Err(ApiError::invalid("Only a range has a second amount"));
    }
    let (kind, value) = match field {
        Field::Amount => {
            let minor = |text: &str| {
                text.trim()
                    .parse::<i64>()
                    .map_err(|_| ApiError::invalid("An amount is a whole number of minor units"))
            };
            let amount = minor(&condition.value)?;
            let value = if op == PlainOp::IsBetween {
                let upper = minor(condition.value_to.as_deref().unwrap_or_default())?;
                if amount > upper {
                    return Err(ApiError::invalid(
                        "The lower amount must not exceed the upper amount",
                    ));
                }
                json!({"num1": amount, "num2": upper})
            } else {
                json!(amount)
            };
            ("number", value)
        }
        Field::Payee | Field::Account => ("id", json!(condition.value)),
        _ => (
            "string",
            Value::String(
                op.literal_pattern(&condition.value)
                    .unwrap_or_else(|| condition.value.clone()),
            ),
        ),
    };
    Ok(json!({ "op": op.stored(), "field": field.stored_name(), "value": value, "type": kind }))
}

/// A stored action in the API's words, or none when it does something the API cannot say.
pub(crate) fn action_data(item: &Item) -> Option<ActionData> {
    let plain = PlainAction::read(item)?;
    let field = match plain.field {
        Field::Category => ActionField::Category,
        Field::Payee => ActionField::Payee,
        Field::Notes => ActionField::Notes,
        Field::Cleared => ActionField::Cleared,
        _ => return None,
    };
    let value = plain.value;
    Some(ActionData {
        field,
        value,
        recurring: None,
    })
}

/// The editor addresses a transfer by account ID, while Actual stores its payee ID.
pub(crate) fn resolved_action(item: &Item, lookup: &Lookup) -> Option<ActionData> {
    let mut action = action_data(item)?;
    if action.field == ActionField::Payee
        && let Some(account) = lookup
            .payees
            .get(&action.value)
            .and_then(|p| p.transfer_account.as_ref())
    {
        action.field = ActionField::TransferAccount;
        action.value.clone_from(account);
    }
    Some(action)
}

pub(crate) fn action_json(action: &ActionData, lookup: &Lookup) -> Result<Value, ApiError> {
    let (field, kind, value) = match action.field {
        ActionField::LinkRecurring => {
            return Err(ApiError::invalid("A recurring action needs a schedule"));
        }
        ActionField::TransferAccount => {
            let payee = lookup
                .transfer_payee(&action.value)
                .ok_or_else(|| ApiError::not_found("This account has no transfer payee"))?;
            ("description", "id", json!(payee.id))
        }
        ActionField::Category => ("category", "id", json!(action.value)),
        ActionField::Payee => ("description", "id", json!(action.value)),
        ActionField::Notes => ("notes", "string", json!(action.value)),
        ActionField::Cleared => {
            let cleared = action.value.parse::<bool>();
            let cleared =
                cleared.map_err(|_| ApiError::invalid("Cleared is set to true or false"))?;
            ("cleared", "boolean", json!(cleared))
        }
    };
    Ok(json!({ "op": "set", "field": field, "value": value, "type": kind }))
}
