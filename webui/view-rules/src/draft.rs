use fgbudget_webui_model::{
    Action, ActionField, Condition, ConditionField, ConditionOp, Rule, RuleInput,
};

/// A rule as the editor starts it: the saved one, or one empty condition and one action.
pub(crate) fn start(rule: Option<&Rule>) -> RuleInput {
    match rule {
        Some(rule) => RuleInput {
            r#match: rule.r#match,
            conditions: rule.conditions.clone(),
            actions: rule.actions.clone(),
        },
        None => RuleInput {
            conditions: vec![blank_condition()],
            actions: vec![blank_action()],
            ..Default::default()
        },
    }
}

pub(crate) fn blank_condition() -> Condition {
    Condition {
        value_to: None,
        field: ConditionField::Payee,
        op: ConditionOp::Is,
        value: String::new(),
    }
}

pub(crate) fn blank_action() -> Action {
    Action {
        recurring: None,
        field: ActionField::Category,
        value: String::new(),
    }
}

/// Changes what a condition looks at. An operator the new field does not have becomes its
/// first, and the value is cleared when it meant something else (a name, an id, an amount).
pub(crate) fn set_field(condition: &mut Condition, field: ConditionField) {
    if condition.field == field {
        return;
    }
    condition.field = field;
    if !field.ops().contains(&condition.op) {
        condition.op = field.ops().first().copied().unwrap_or(ConditionOp::Is);
    }
    condition.value = if field == ConditionField::ScheduledDate {
        "near".into()
    } else {
        String::new()
    };
    condition.value_to = None;
}

pub(crate) fn set_op(condition: &mut Condition, op: ConditionOp) {
    if condition.field == ConditionField::Payee
        && op.is_text_match() != condition.op.is_text_match()
    {
        condition.value.clear();
    }
    if op != ConditionOp::IsBetween {
        condition.value_to = None;
    }
    condition.op = op;
}

/// Changes what an action sets. "Mark cleared" has no value to type, so it carries `true`.
pub(crate) fn set_action(action: &mut Action, field: ActionField) {
    if action.field == field {
        return;
    }
    action.field = field;
    action.recurring = (field == ActionField::LinkRecurring)
        .then(|| fgbudget_webui_model::RuleRecurring::Existing { id: String::new() });
    action.value = if field == ActionField::Cleared {
        "true".to_owned()
    } else {
        String::new()
    };
}

pub(crate) fn field_key(field: ConditionField) -> &'static str {
    field.label()
}

pub(crate) fn action_key(field: ActionField) -> &'static str {
    field.label()
}
