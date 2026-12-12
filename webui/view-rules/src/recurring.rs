use dioxus::prelude::*;
use fgbudget_webui_component_kit::{DateInput, Field, Picker, Select, TextInput, options};
use fgbudget_webui_model::{RecurringCadence, RuleInput, RuleRecurring};

use crate::parts::Choices;

fn edit_target(mut rule: Signal<RuleInput>, index: usize, edit: impl FnOnce(&mut RuleRecurring)) {
    if let Some(target) = rule
        .write()
        .actions
        .get_mut(index)
        .and_then(|a| a.recurring.as_mut())
    {
        edit(target);
    }
}

#[component]
pub(crate) fn RecurringAction(
    rule: Signal<RuleInput>,
    index: usize,
    choices: Choices,
    owned: bool,
) -> Element {
    let Some(target) = rule().actions.get(index).and_then(|a| a.recurring.clone()) else {
        return rsx! {};
    };
    rsx! {
        if !owned {
            Field { label: "Recurring item", for_id: "recurring-mode-{index}",
                Select {
                    id: "recurring-mode-{index}", label: "Recurring item",
                    options: options([("existing","Link an existing item"), ("new","Create an item")]),
                    value: if matches!(target, RuleRecurring::Existing { .. }) { "existing" } else { "new" },
                    onchange: move |mode| edit_target(rule, index, |item| {
                        *item = if mode == "new" {
                            RuleRecurring::Schedule { name: None, cadence: RecurringCadence::Monthly, next_due: String::new() }
                        } else {
                            RuleRecurring::Existing { id: String::new() }
                        };
                    }),
                }
            }
        }
        match target {
            RuleRecurring::Existing { id } => rsx! {
                Field { label: "Item", for_id: "recurring-item-{index}",
                    Picker {
                        id: "recurring-item-{index}", label: "Existing recurring item",
                        options: choices.schedules, value: id,
                        onchange: move |id| edit_target(rule, index, |item| *item = RuleRecurring::Existing { id }),
                    }
                }
            },
            RuleRecurring::Schedule { name, cadence, next_due } => rsx! {
                Field { label: "Name", for_id: "recurring-name-{index}",
                    TextInput {
                        id: "recurring-name-{index}", label: "Item name", placeholder: "Payee name by default",
                        value: name.unwrap_or_default(),
                        oninput: move |text: String| edit_target(rule, index, |item| {
                            if let RuleRecurring::Schedule { name, .. } = item {
                                *name = (!text.trim().is_empty()).then_some(text);
                            }
                        }),
                    }
                }
                div { class: "schedule-dates",
                Field { label: "Cadence", for_id: "recurring-cadence-{index}",
                    Select {
                        id: "recurring-cadence-{index}", label: "Cadence",
                        options: options(RecurringCadence::CHOICES.into_iter()
                            .chain((cadence == RecurringCadence::Other).then_some(cadence))
                            .map(|c| (c.as_str(), c.label()))),
                        value: cadence.as_str(),
                        onchange: move |key| edit_target(rule, index, |item| {
                            if let RuleRecurring::Schedule { cadence, .. } = item
                                && let Some(selected) = RecurringCadence::CHOICES.into_iter().find(|c| c.as_str() == key)
                            {
                                *cadence = selected;
                            }
                        }),
                    }
                }
                Field { label: if owned { "Next due" } else { "First date" }, for_id: "recurring-date-{index}",
                    DateInput {
                        id: "recurring-date-{index}", value: next_due,
                        oninput: move |text: String| edit_target(rule, index, |item| {
                            if let RuleRecurring::Schedule { next_due, .. } = item { *next_due = text; }
                        }),
                    }
                }
                }
            },
        }
    }
}
