use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, Sheet};
use fgbudget_webui_model::{
    Date, Id, RecurringDecideInput, RecurringDecided, RecurringDecision, RecurringSuggestion,
    RecurringUndo,
};
use fgbudget_webui_provider_backend::{Api, ToastAction, use_api, use_write};

use crate::words::{decide_words, decided_words, expected, suggestion_line, toggled};

/// One decision about to go to several suggestions, waiting for a yes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deciding {
    pub suggestions: Vec<RecurringSuggestion>,
    pub action: RecurringDecision,
}

/// Says what was decided and offers to take it back.
pub(crate) fn undo_toast(api: Api, said: String, undo: Option<RecurringUndo>) {
    let Some(undo) = undo else {
        return api.toast(said);
    };
    let action = ToastAction::new("Undo", move || {
        let (backend, undo) = (api.backend(), undo.clone());
        api.run(
            async move { backend.undo_recurring(undo).await },
            move |_| api.toast("Undone"),
        );
    });
    api.offer(said, action);
}

/// One suggestion in the sheet, with a tick so it can be left out.
#[component]
fn PickLine(
    found: RecurringSuggestion,
    today: Date,
    is_on: bool,
    ontoggle: EventHandler<Id>,
) -> Element {
    let payee = found.payee.clone().unwrap_or_default();
    let id = found.id.clone();
    rsx! {
        button {
            class: "rw",
            r#type: "button",
            role: "checkbox",
            "aria-checked": "{is_on}",
            onclick: move |_| ontoggle.call(id.clone()),
            span { class: "p",
                span { class: if is_on { "ck on" } else { "ck" }, "aria-hidden": "true",
                    if is_on {
                        Glyph { icon: Icon::Check, size: IconSize::Small }
                    }
                }
                span { class: "trunc", "{payee}" }
            }
            span { class: "r n", "{expected(found.amount_low, found.amount_high)}" }
            span { class: "c trunc", "{suggestion_line(&found, today)}" }
        }
    }
}

/// Before one decision goes to several suggestions: each with a tick so some can be left
/// out, and the count on the button. The toast offers the undo.
#[component]
pub(crate) fn DecideSheet(
    deciding: Deciding,
    today: Date,
    onclose: EventHandler<()>,
    /// After the decision went through.
    ondone: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let mut left_out = use_signal(Vec::<Id>::new);
    let action = deciding.action;
    let ticked: Vec<Id> = deciding
        .suggestions
        .iter()
        .map(|found| found.id.clone())
        .filter(|id| !left_out().contains(id))
        .collect();
    let count = ticked.len();
    let send = use_callback(move |()| {
        let backend = api.backend();
        let input = RecurringDecideInput {
            ids: ticked.clone(),
            action,
        };
        write.submit(
            async move { backend.decide_recurring(input).await },
            move |answer: &RecurringDecided| {
                let said = decided_words(action, answer.done, answer.skipped.len());
                undo_toast(api, said, answer.undo.clone());
                String::new()
            },
            ondone,
        );
    });
    rsx! {
        Sheet { title: "{decide_words(action, deciding.suggestions.len())}?", onclose,
            div { class: "pick confirm", role: "list",
                for found in deciding.suggestions.iter().cloned() {
                    PickLine {
                        key: "{found.id}",
                        is_on: !left_out().contains(&found.id),
                        found,
                        today,
                        ontoggle: move |id: Id| left_out.set(toggled(&left_out(), &id)),
                    }
                }
            }
            if !write.problem().is_empty() {
                p { class: "hint warn", role: "alert", id: "rec-decide-refused", "Not done. {write.problem()}" }
            }
            div { class: "foot",
                Button { is_disabled: count == 0, is_busy: write.is_busy(), onclick: move |_| send.call(()), "{decide_words(action, count)}" }
            }
        }
    }
}
