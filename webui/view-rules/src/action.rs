use crate::draft::{action_key, set_action};
use crate::parts::{Choices, Remove, with_blank};
use crate::recurring::RecurringAction;
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Picker, Select, TextInput, options};
use fgbudget_webui_model::{ActionField, RuleInput};

/// One action: what to set, and to what.
#[component]
pub(crate) fn ActionRow(
    rule: Signal<RuleInput>,
    index: usize,
    choices: Choices,
    recurring_on: bool,
    owned: bool,
    onremove: EventHandler<()>,
) -> Element {
    let mut rule = rule;
    let Some(action) = rule().actions.get(index).cloned() else {
        return rsx! {};
    };
    let number = index + 1;
    rsx! {
        div { class: "cond act", role: "group", "aria-label": "Action {number}",
            if owned && action.field == ActionField::LinkRecurring { strong { class:"full", "Link to recurring item" } } else { div { class: "full",
                Select {
                    id: "action-field-{index}",
                    label: "Action {number}",
                    options: options(ActionField::ALL.into_iter().filter(|field| recurring_on || *field != ActionField::LinkRecurring).map(|field| (action_key(field), field.label()))),
                    value: action_key(action.field),
                    onchange: move |key: String| {
                        if let (Some(field), Some(held)) = (ActionField::ALL.into_iter().find(|field| action_key(*field) == key), rule.write().actions.get_mut(index)) {
                            set_action(held, field);
                        }
                    },
                }
            }
            }
            Remove { label: "Remove action {number}", is_disabled: rule().actions.len() <= 1 || (owned && action.field == ActionField::LinkRecurring), onclick: move |()| {
                let mut held = rule.write();
                if index < held.actions.len() {
                    held.actions.remove(index);
                    onremove.call(());
                }
            } }
            if action.field == ActionField::LinkRecurring {
                div { class:"full", RecurringAction { rule, index, choices, owned } }
            } else if action.field == ActionField::Cleared {
                div {class:"full", Select { id:"action-value-{index}", label:"Clearing status", options:options([("true","Cleared"),("false","Uncleared")]), value:action.value.clone(), onchange:move |value| if let Some(a)=rule.write().actions.get_mut(index){a.value=value;} } }
            } else {
                div { class: "full",
                    if matches!(action.field, ActionField::Category | ActionField::Payee) {
                        Picker {
                            id: "action-value-{index}",
                            label: "Action {number} value",
                            recent_name: if action.field == ActionField::Category { "category" } else { "" },
                            options: if action.field == ActionField::Category { choices.categories.clone() } else { choices.payees.clone() },
                            value: action.value.clone(),
                            onchange: move |value| {
                                if let Some(held) = rule.write().actions.get_mut(index) {
                                    held.value = value;
                                }
                            },
                        }
                    } else if action.field == ActionField::TransferAccount {
                        Select {
                            id: "action-value-{index}",
                            label: "Transfer account",
                            options: with_blank(&choices.transfer_accounts),
                            value: action.value.clone(),
                            onchange: move |value| {
                                if let Some(held) = rule.write().actions.get_mut(index) {
                                    held.value = value;
                                }
                            },
                        }
                    } else {
                        TextInput {
                            id: "action-value-{index}",
                            label: "Action {number} value",
                            value: action.value.clone(),
                            placeholder: "Value",
                            oninput: move |value| {
                                if let Some(held) = rule.write().actions.get_mut(index) {
                                    held.value = value;
                                }
                            },
                        }
                    }
                }
            }
        }
    }
}
