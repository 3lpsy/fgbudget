use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{
    Button, ButtonKind, ListCount, Section, SectionError, SectionWaiting,
};
use fgbudget_webui_hook_resource::{ResourceState, use_paged_list};
use fgbudget_webui_model::{Date, Id, RecurringDecision, RecurringSuggestion};
use fgbudget_webui_provider_backend::use_api;

use crate::decide::{DecideSheet, Deciding};
use crate::words::{count_line, day_words, decide_words, expected, suggestion_line, toggled};

const TITLE: &str = "Suggestions";

/// One series found in the history: a tick, what it is, and Edit to adjust it into an item.
#[component]
fn SuggestionRow(
    found: RecurringSuggestion,
    today: Date,
    is_ticked: bool,
    can_write: bool,
    ontick: EventHandler<Id>,
    onedit: EventHandler<RecurringSuggestion>,
) -> Element {
    let payee = found.payee.clone().unwrap_or_else(|| "No payee".to_owned());
    let account = found.account.clone().unwrap_or_default();
    let (id, edited) = (found.id.clone(), found.clone());
    rsx! {
        div { class: if is_ticked { "rsg on" } else { "rsg" }, role: "group", "aria-label": "{payee}",
            if can_write {
                button {
                    class: "rck",
                    r#type: "button",
                    role: "checkbox",
                    "aria-checked": "{is_ticked}",
                    "aria-label": "Pick {payee}",
                    onclick: move |_| ontick.call(id.clone()),
                    span { class: if is_ticked { "ck on" } else { "ck" }, "aria-hidden": "true",
                        if is_ticked {
                            Glyph { icon: Icon::Check, size: IconSize::Small }
                        }
                    }
                }
            }
            span { class: "p trunc", "{payee}" }
            span { class: "rc rcad", "{found.cadence.label()}" }
            span { class: "rc racc trunc", "{account}" }
            span { class: "rc rnext", "{day_words(found.next_due, today)}" }
            span { class: "rc rconf n", "{found.confidence}%" }
            span { class: "r n", "{expected(found.amount_low, found.amount_high)}" }
            span { class: "sub trunc", "{suggestion_line(&found, today)}" }
            if can_write {
                Button { kind: ButtonKind::Quiet, label: "Edit {payee}", onclick: move |_| onedit.call(edited.clone()), "Edit" }
            }
        }
    }
}

/// The series detection found, surest first, a page at a time. Ticked, they are confirmed or
/// dismissed together after the sheet has asked; Edit opens one as a new item to adjust.
#[component]
pub(crate) fn Suggestions(today: Date, onedit: EventHandler<RecurringSuggestion>) -> Element {
    let can_write = use_api().is_writer();
    let mut ticked = use_signal(Vec::<Id>::new);
    let mut deciding = use_signal(|| None::<Deciding>);
    let mut found = use_paged_list(
        || (),
        |backend, (), page| async move { backend.recurring_suggestions_page(page).await },
    );
    // Reads the list as it is when pressed: a tick on a row that has left it counts for nothing.
    let ask = use_callback(move |action: RecurringDecision| {
        let ResourceState::Ready(((), listing)) = found.state() else {
            return;
        };
        let ids = ticked.peek().clone();
        let suggestions = listing
            .items
            .into_iter()
            .filter(|one| ids.contains(&one.id))
            .collect();
        deciding.set(Some(Deciding {
            suggestions,
            action,
        }));
    });
    let listing = match found.state() {
        ResourceState::Loading => {
            return rsx! {
                SectionWaiting { title: TITLE, rows: 3 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                SectionError { title: TITLE, error: error.to_string(), onretry: move |()| found.restart() }
            };
        }
        ResourceState::Ready(((), listing)) => listing,
    };
    if listing.items.is_empty() {
        return rsx! {};
    }
    let shown = listing.items.len();
    let held = ticked();
    let count = listing
        .items
        .iter()
        .filter(|one| held.contains(&one.id))
        .count();
    let line = count_line(shown, listing.has_more, "suggestion", "suggestions");
    rsx! {
        Section {
            title: TITLE,
            action: rsx! {
                if can_write {
                    div { class: "rsga",
                        Button { kind: ButtonKind::Quiet, is_disabled: count == 0, onclick: move |_| ask.call(RecurringDecision::Dismiss), "{decide_words(RecurringDecision::Dismiss, count)}" }
                        Button { kind: ButtonKind::Quiet, is_disabled: count == 0, onclick: move |_| ask.call(RecurringDecision::Confirm), "{decide_words(RecurringDecision::Confirm, count)}" }
                    }
                }
            },
            div { class: "rsgh", "aria-hidden": "true",
                span {}
                span { "Payee" }
                span { "Cadence" }
                span { "Account" }
                span { "Next due" }
                span { class: "n", "Confidence" }
                span { class: "n", "Amount" }
                span {}
            }
            for one in listing.items.iter().cloned() {
                SuggestionRow {
                    key: "{one.id}",
                    is_ticked: held.contains(&one.id),
                    found: one,
                    today,
                    can_write,
                    ontick: move |id: Id| ticked.set(toggled(&ticked(), &id)),
                    onedit,
                }
            }
            ListCount { id: "rec-suggestion-count", line, shown, has_more: listing.has_more, is_busy: found.is_reading(), onmore: move |()| found.more() }
        }
        if let Some(asked) = deciding() {
            DecideSheet {
                deciding: asked,
                today,
                onclose: move |()| deciding.set(None),
                ondone: move |()| {
                    ticked.set(Vec::new());
                    deciding.set(None);
                },
            }
        }
    }
}
