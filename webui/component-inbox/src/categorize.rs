use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon};
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem, Picker, Picks};
use fgbudget_webui_model::{
    Confidence, InboxBulkAction, InboxBulkDone, InboxBulkInput, InboxCounts, InboxItem, InboxRules,
    Resolution, Suggestion,
};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::always::{always_line, always_yes, filed_words};
use crate::clash::{Clash, clash, is_move};
use crate::filing::{filed_toast, held};

/// A transaction without a category. With a suggestion: Accept files this one, Accept always
/// also makes a rule for its payee (or updates the one that files it elsewhere) and files the
/// payee's other waiting items, after saying so; Change chooses another category.
#[component]
pub(crate) fn CategorizeBody(
    item: InboxItem,
    suggestion: Option<Suggestion>,
    categories: Picks,
    is_compact: bool,
    /// The other waiting items of the same payee, which "always" files too.
    siblings: Vec<InboxItem>,
) -> Element {
    let api = use_api();
    let id = item.id.clone();
    let has_suggestion = suggestion.is_some();
    let mut is_choosing = use_signal(move || !has_suggestion);
    let suggested = suggestion
        .as_ref()
        .map(|suggestion| suggestion.category_id.clone())
        .unwrap_or_default();
    let mut chosen = use_signal(|| suggested.clone());
    // The category "always" was pressed with and, once read, what the rules say about it.
    let mut asking = use_signal(|| None::<(String, Option<Clash>)>);
    let is_sure = suggestion
        .as_ref()
        .is_some_and(|suggestion| suggestion.confidence == Confidence::High);
    let picker = categories.clone();
    let names = categories.clone();
    let name_of = move |category_id: &str| {
        names
            .iter()
            .find(|option| option.value == category_id)
            .map(|option| option.label.clone())
            .unwrap_or_default()
    };
    let named = name_of.clone();
    let one = item.clone();
    let (write, mut is_filed) = (use_write(), use_signal(|| false));
    // Filed: the card waits for the inbox to drop it and takes no second answer meanwhile.
    let filed = use_callback(move |()| is_filed.set(true));
    let is_answering = write.is_busy() || is_filed();
    let accept = use_callback(move |category_id: String| {
        if category_id.is_empty() || *is_filed.peek() {
            return;
        }
        let said = format!("Filed under {}", named(&category_id));
        let (backend, id, rows) = (api.backend(), one.id.clone(), vec![held(&one)]);
        let resolution = Resolution::Categorize {
            category_id,
            always: false,
        };
        write.submit(
            async move { backend.resolve_inbox(&id, resolution).await },
            move |counts: &InboxCounts| {
                api.know_inbox_counts(*counts);
                filed_toast(api, said, rows, InboxRules::default());
                String::new()
            },
            filed,
        );
    });
    let (all, named) = (item.clone(), name_of.clone());
    let others = siblings.clone();
    let payee_id = item.transaction.payee_id.clone();
    // Reads the rules first, so the question says what is already there.
    let ask = use_callback(move |category_id: String| {
        asking.set(Some((category_id.clone(), None)));
        let (backend, payee_id) = (api.backend(), payee_id.clone());
        spawn(async move {
            match backend.rules().await {
                Ok(rules) => {
                    let found = clash(&rules, payee_id.as_deref(), &category_id);
                    let is_still_asked = asking
                        .peek()
                        .as_ref()
                        .is_some_and(|(asked, _)| *asked == category_id);
                    if is_still_asked {
                        asking.set(Some((category_id, Some(found))));
                    }
                }
                Err(error) => {
                    asking.set(None);
                    api.handle_error(&error);
                }
            }
        });
    });
    let always = use_callback(move |(category_id, found): (String, Clash)| {
        if *is_filed.peek() {
            return;
        }
        let mut items = vec![all.clone()];
        items.extend(others.iter().cloned());
        let name = named(&category_id);
        let is_lasting = !matches!(found, Clash::Other { .. }) || is_move(&found);
        // One write files them all and gives the payee its rule, as `found` said it would.
        let input = InboxBulkInput {
            ids: items.iter().map(|item| item.id.clone()).collect(),
            action: InboxBulkAction::Categorize {
                category_id,
                always: true,
            },
        };
        let backend = api.backend();
        write.submit(
            async move { backend.bulk_inbox(input).await },
            move |done: &InboxBulkDone| {
                api.know_inbox_counts(done.counts);
                let said = filed_words(&name, done.applied, &done.skipped, is_lasting);
                let rows: Vec<_> = items
                    .iter()
                    .filter(|item| !done.skipped.iter().any(|skip| skip.id == item.id))
                    .map(held)
                    .collect();
                filed_toast(api, said, rows, done.rules.clone());
                String::new()
            },
            filed,
        );
    });
    let payee = item.transaction.payee_name.clone();
    let yes = match asking() {
        Some((_, Some(found))) => always_yes(&found),
        _ => "Always file",
    };
    let question = match asking() {
        Some((category_id, Some(found))) => {
            let more = siblings.len();
            always_line(&payee, &name_of(&category_id), more, &found, &name_of)
        }
        Some((_, None)) => format!("Checking the rules for {payee}"),
        None => String::new(),
    };
    rsx! {
        if let Some(suggestion) = &suggestion {
            div { class: if is_sure { "sug" } else { "sug unsure" },
                Glyph { icon: Icon::Spark }
                span {
                    if is_sure { "Suggested " } else { "Maybe " }
                    b { "{suggestion.category_name}" }
                }
                span { class: "why", "{suggestion.reason}" }
            }
        }
        FormProblem { text: write.problem() }
        if let Some((category_id, found)) = asking() {
            p { class: "hint ask", id: "always-{id}", role: "status", "{question}" }
            div { class: "acts",
                Button {
                    icon: Icon::Bolt,
                    is_busy: found.is_none() || is_answering,
                    onclick: {
                        let found = found.clone();
                        move |_| {
                            if let Some(found) = found.clone() {
                                always.call((category_id.clone(), found));
                            }
                        }
                    },
                    "{yes}"
                }
                Button { kind: ButtonKind::Quiet, is_disabled: is_answering, onclick: move |_| asking.set(None), "Cancel" }
            }
        } else if is_choosing() {
            div { class: "acts",
                Picker {
                    id: "choose-{id}",
                    label: "Category",
                    placeholder: "Choose a category",
                    recent_name: "category",
                    options: picker,
                    value: chosen(),
                    onchange: move |category_id| chosen.set(category_id),
                }
            }
            div { class: "acts",
                Button { is_busy: is_answering, is_disabled: chosen().is_empty(), onclick: move |_| accept.call(chosen()), "Apply" }
                if !is_compact {
                    Button { kind: ButtonKind::Quiet, is_disabled: chosen().is_empty() || is_answering, onclick: move |_| ask.call(chosen()), "Apply always" }
                }
                if has_suggestion {
                    Button { kind: ButtonKind::Quiet, is_disabled: is_answering, onclick: move |_| is_choosing.set(false), "Back" }
                }
            }
        } else {
            div { class: "acts",
                Button {
                    kind: if is_sure { ButtonKind::Primary } else { ButtonKind::Quiet },
                    is_busy: is_answering,
                    onclick: {
                        let category_id = suggested.clone();
                        move |_| accept.call(category_id.clone())
                    },
                    "Accept"
                }
                if !is_compact {
                    Button {
                        kind: ButtonKind::Quiet,
                        is_disabled: is_answering,
                        onclick: {
                            let category_id = suggested.clone();
                            move |_| ask.call(category_id.clone())
                        },
                        "Accept always"
                    }
                }
                button { class: "link", r#type: "button", disabled: is_answering, onclick: move |_| is_choosing.set(true),
                    if is_sure { "Change" } else { "Choose" }
                }
            }
        }
    }
}
