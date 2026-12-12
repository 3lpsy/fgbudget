use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, IconButton, Select, TextInput, options};
use fgbudget_webui_model::{MAX_MAIL_CONDITIONS, MailCondition, MailConditionKind};

use crate::rule_draft::RuleDraft;

/// One condition: what it looks at, the value, and its removal while others are left.
#[component]
fn ConditionRow(
    index: usize,
    condition: MailCondition,
    is_only: bool,
    draft: Signal<RuleDraft>,
    onedit: EventHandler<()>,
) -> Element {
    let mut draft = draft;
    let number = index + 1;
    let kinds = options(MailConditionKind::ALL.map(|kind| (kind.as_str(), kind.label())));
    rsx! {
        div { class: "mcond",
            Select {
                id: "rule-kind-{index}",
                label: "Condition {number}",
                options: kinds,
                value: condition.kind.as_str(),
                onchange: move |value: String| {
                    onedit.call(());
                    let kind = MailConditionKind::named(&value);
                    if let (Some(kind), Some(held)) = (kind, draft.write().conditions.get_mut(index)) {
                        held.kind = kind;
                    }
                },
            }
            TextInput {
                id: "rule-value-{index}",
                value: condition.value.clone(),
                label: "Value of condition {number}",
                oninput: move |text: String| {
                    onedit.call(());
                    if let Some(held) = draft.write().conditions.get_mut(index) {
                        held.value = text;
                    }
                },
            }
            if !is_only {
                IconButton {
                    icon: Icon::Close,
                    label: "Remove condition {number}",
                    onclick: move |_| {
                        onedit.call(());
                        let mut held = draft.write();
                        if index < held.conditions.len() {
                            held.conditions.remove(index);
                        }
                    },
                }
            }
        }
    }
}

/// A rule's conditions, every one of which must hold: one to ten.
#[component]
pub(crate) fn Conditions(draft: Signal<RuleDraft>, onedit: EventHandler<()>) -> Element {
    let mut draft = draft;
    let held = draft.read().conditions.clone();
    let is_only = held.len() == 1;
    let has_room = held.len() < MAX_MAIL_CONDITIONS;
    rsx! {
        fieldset { class: "field mconds",
            legend { class: "lab", "When all of these hold" }
            for (index, condition) in held.into_iter().enumerate() {
                ConditionRow { key: "{index}", index, condition, is_only, draft, onedit }
            }
            if has_room {
                Button {
                    kind: ButtonKind::Quiet,
                    icon: Icon::Plus,
                    onclick: move |_| {
                        onedit.call(());
                        draft.write().add_condition();
                    },
                    "Add condition"
                }
            }
        }
    }
}
