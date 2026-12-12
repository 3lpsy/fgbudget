use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, Segmented, Sheet, options};
use fgbudget_webui_model::{Match, Rule};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::draft::{blank_action, blank_condition, start};
use crate::parts::Choices;
use crate::{
    action::ActionRow,
    condition::ConditionRow,
    sentences::{action_sentence, condition_sentence},
};
use fgbudget_webui_component_icons::{Glyph, IconSize};
use fgbudget_webui_component_kit::{ErrorState, PickOption};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{
    ActionField, ConditionField, RecurringQuery, RecurringStatus, read_listing,
};

#[derive(Clone, Copy, PartialEq)]
enum Selected {
    Condition(usize),
    Action(usize),
}

#[component]
fn Sentence(
    id: String,
    label: &'static str,
    text: String,
    expanded: bool,
    onclick: EventHandler<()>,
) -> Element {
    let controls = format!("{id}-fields");
    let detail = text.strip_prefix(label).unwrap_or(&text).trim_start();
    rsx! {
        button {
            id, class: "rule-sentence", r#type: "button", "aria-label": "{text}",
            "aria-expanded": "{expanded}", "aria-controls": controls,
            onclick: move |_| onclick.call(()),
            span { class:"rule-label", "{label} " }
            span { "{detail}" }
            Glyph { icon: if expanded {Icon::Down} else {Icon::Right}, size: IconSize::Small }

        }
    }
}

/// The rule editor: when all or any of the conditions hold, do the actions.
#[component]
pub(crate) fn RuleSheet(
    rule: Option<Rule>,
    recurring_on: bool,
    choices: Choices,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let schedule_id = rule.as_ref().and_then(|r| r.recurring_id.clone());
    let mut selected = use_signal(|| rule.is_none().then_some(Selected::Condition(0)));
    let mut toggle = move |row| {
        let open = *selected.peek();
        selected.set((open != Some(row)).then_some(row));
    };
    let id = rule.as_ref().map(|rule| rule.id.clone());
    let mut draft = use_signal(|| start(rule.as_ref()));
    let needs_items = use_memo(move || {
        recurring_on
            && draft
                .read()
                .actions
                .iter()
                .any(|a| a.field == ActionField::LinkRecurring)
    });
    let mut items = use_backend_resource(move |backend| {
        let needed = needs_items();
        async move {
            if !needed {
                return Ok(Vec::new());
            }
            let page = read_listing(u32::MAX, |request| {
                backend.recurring_page(
                    RecurringQuery {
                        status: Some(RecurringStatus::Active),
                        ..Default::default()
                    },
                    request,
                )
            })
            .await?;
            Ok(page
                .items
                .into_iter()
                .map(|i| PickOption::new(i.id, i.name, i.status.label()))
                .collect::<Vec<_>>())
        }
    });
    let mut choices = choices;
    if let ResourceState::Ready(picks) = items.state() {
        choices.schedules = picks;
    }
    let write = use_write();
    use_effect(move || {
        draft.with(|_| write.clear());
    });
    let mut is_confirming = use_signal(|| false);
    let current = draft();
    let has_date = current
        .conditions
        .iter()
        .any(|c| c.field == ConditionField::ScheduledDate);
    let (save_id, delete_id, is_edit) = (id.clone(), id.clone(), id.is_some());
    let save = move |_| {
        let input = draft.peek().clone();
        if let Some(why) = input.problem() {
            return write.refuse(why);
        }
        let (backend, id) = (api.backend(), save_id.clone());
        match id {
            Some(id) => write.submit(
                async move { backend.update_rule(&id, input).await },
                |_| "Rule saved".to_owned(),
                onclose,
            ),
            None => write.submit(
                async move { backend.create_rule(input).await },
                |_| "Rule added".to_owned(),
                onclose,
            ),
        }
    };
    let delete = move |_| {
        if let Some(id) = delete_id.clone() {
            let backend = api.backend();
            write.submit(
                async move { backend.delete_rule(&id).await },
                |()| "Rule deleted".to_owned(),
                onclose,
            );
        }
    };
    rsx! {
        Sheet { title: if is_edit { "Edit rule" } else { "New rule" }, onclose,
            div { class:"unified-rule",
                div { class: "sec",
                    h2 { "When" }
                    Segmented {
                        label: "Conditions that must hold",
                        options: options([("all", "All"), ("any", "Any")]),
                        value: if current.r#match == Match::Any { "any" } else { "all" },
                        onchange: move |key: String| draft.write().r#match = if key == "any" { Match::Any } else { Match::All },
                    }
                }
                for index in 0..current.conditions.len() {
                    div { key:"c{index}",class:"rule-line",
                        Sentence {
                            id: "condition-summary-{index}",
                            label: current.conditions[index].field.label(),
                            text: condition_sentence(&current.conditions[index], &choices),
                            expanded: selected() == Some(Selected::Condition(index)),
                            onclick: move |()| toggle(Selected::Condition(index)),
                        }
                        div { id:"condition-summary-{index}-fields",hidden:selected()!=Some(Selected::Condition(index)),
                            ConditionRow { rule: draft,index, choices: choices.clone(), recurring_on,onremove:move |()| selected.set(None) }
                        }
                    }
                }
                div { class: "acts",
                    Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| { let index=draft.peek().conditions.len(); draft.write().conditions.push(blank_condition());selected.set(Some(Selected::Condition(index))); }, "Add condition" }
                }
                div { class: "sec",
                    h2 { "Then" }
                }
                for index in 0..current.actions.len() {
                    div { key:"a{index}",class:"rule-line",
                        Sentence {
                            id: "action-summary-{index}",
                            label: current.actions[index].field.label(),
                            text: action_sentence(&current.actions[index], &choices, has_date),
                            expanded: selected() == Some(Selected::Action(index)),
                            onclick: move |()| toggle(Selected::Action(index)),
                        }
                        div { id:"action-summary-{index}-fields", hidden:selected()!=Some(Selected::Action(index)),
                            ActionRow { rule: draft, index, choices: choices.clone(), recurring_on, owned:schedule_id.is_some(), onremove:move |()| selected.set(None) }
                        }
                    }
                }
                div { class: "acts",
                    Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| {let index=draft.peek().actions.len();draft.write().actions.push(blank_action());selected.set(Some(Selected::Action(index)));}, "Add action" }
                }
                if let ResourceState::Failed(error)=items.state() {
                    ErrorState {message:error.to_string(), onretry:move |()|items.restart()}
                }
                if !write.problem().is_empty() {
                    p { class: "hint warn", role: "alert", id: "rule-problem", "{write.problem()}" }
                }
                if is_edit && is_confirming() {
                    p { class: "hint", "Transactions it already filed stay as they are." }
                    div { class: "foot",
                        Button { kind: ButtonKind::Quiet, onclick: move |_| is_confirming.set(false), "Keep" }
                        Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), onclick: delete, "Delete for good" }
                    }
                } else {
                    div { class: "foot",
                        Button { is_busy: write.is_busy(), onclick: save, if is_edit { "Save" } else { "Add rule" } }
                    }
                    if is_edit && schedule_id.is_none() {
                        div { class: "apart",
                            Button { kind: ButtonKind::Remove, icon: Icon::Trash, onclick: move |_| is_confirming.set(true), "Delete rule" }
                        }
                    }
                }
            }
        }
    }
}
