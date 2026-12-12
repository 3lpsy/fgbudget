use crate::draft::{field_key, set_field, set_op};
use crate::parts::{AmountValue, Choices, Remove, with_blank};
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Picker, Select, TextInput, options};
use fgbudget_webui_model::{ConditionField, ConditionOp, RuleInput};

/// One condition: what to look at, how to compare, and the value.
#[component]
pub(crate) fn ConditionRow(
    rule: Signal<RuleInput>,
    index: usize,
    choices: Choices,
    recurring_on: bool,
    onremove: EventHandler<()>,
) -> Element {
    let mut rule = rule;
    let Some(condition) = rule().conditions.get(index).cloned() else {
        return rsx! {};
    };
    let number = index + 1;
    rsx! {
        div { class: "cond", role: "group", "aria-label": "Condition {number}",
            Select {
                id: "condition-field-{index}",
                label: "Condition {number} looks at",
                options: options(ConditionField::ALL.into_iter().filter(|field| recurring_on || *field != ConditionField::ScheduledDate).map(|field| (field_key(field), field.label()))),
                value: field_key(condition.field),
                onchange: move |key: String| {
                    if let (Some(field), Some(held)) = (ConditionField::ALL.into_iter().find(|field| field_key(*field) == key), rule.write().conditions.get_mut(index)) {
                        set_field(held, field);
                    }
                },
            }
            Select {
                id: "condition-op-{index}",
                label: "Condition {number} compares",
                options: options(condition.field.ops().iter().map(|op| (op.label(), op.label()))),
                value: condition.op.label(),
                onchange: move |key: String| {
                    if let (Some(op), Some(held)) = (condition.field.ops().iter().find(|op| op.label() == key), rule.write().conditions.get_mut(index)) {
                        set_op(held, *op);
                    }
                },
            }
            Remove { label: "Remove condition {number}", is_disabled: rule().conditions.len() <= 1, onclick: move |()| {
                let mut held = rule.write();
                if index < held.conditions.len() {
                    held.conditions.remove(index);
                    onremove.call(());
                }
            } }
            div { class: "full",
                if condition.field == ConditionField::ScheduledDate {
                    Select { id: "condition-value-{index}", label: "Date matching", options: options([("near","Near scheduled date"),("any","Any date")]), value: condition.value.clone(),
                        onchange: move |value| if let Some(held) = rule.write().conditions.get_mut(index) { held.value = value; }
                    }
                } else if condition.field == ConditionField::Payee && !condition.op.is_text_match() {
                    Picker {
                        id: "condition-value-{index}",
                        label: "Condition {number} value",
                        options: choices.payees.clone(),
                        value: condition.value.clone(),
                        onchange: move |value| {
                            if let Some(held) = rule.write().conditions.get_mut(index) {
                                held.value = value;
                            }
                        },
                    }
                } else if condition.field == ConditionField::Account {
                    Select {
                        id: "condition-value-{index}",
                        label: "Condition {number} value",
                        options: with_blank(&choices.accounts),
                        value: condition.value.clone(),
                        onchange: move |value| {
                            if let Some(held) = rule.write().conditions.get_mut(index) {
                                held.value = value;
                            }
                        },
                    }
                } else if condition.field == ConditionField::Amount {
                    if condition.op == ConditionOp::IsBetween {
                        label { r#for: "condition-value-{index}", "From" }
                    }
                    AmountValue {
                        id: "condition-value-{index}",
                        label: if condition.op == ConditionOp::IsBetween { format!("Condition {number} lower amount") } else { format!("Condition {number} value") },
                        minor: condition.value.clone(),
                        onchange: move |value| {
                            if let Some(held) = rule.write().conditions.get_mut(index) {
                                held.value = value;
                            }
                        },
                    }
                    if condition.op == ConditionOp::IsBetween {
                        label { r#for: "condition-upper-{index}", "Through" }
                        AmountValue {
                            id: "condition-upper-{index}",
                            label: "Condition {number} upper amount",
                            minor: condition.value_to.clone().unwrap_or_default(),
                            onchange: move |value| {
                                if let Some(held) = rule.write().conditions.get_mut(index) {
                                    held.value_to = Some(value);
                                }
                            },
                        }
                    }
                } else {
                    TextInput {
                        id: "condition-value-{index}",
                        label: "Condition {number} value",
                        value: condition.value.clone(),
                        placeholder: "Value",
                        oninput: move |value| {
                            if let Some(held) = rule.write().conditions.get_mut(index) {
                                held.value = value;
                            }
                        },
                    }
                }
            }
        }
    }
}
