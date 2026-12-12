use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Field, Segmented, TextInput, options};
use fgbudget_webui_model::{Date, ReferenceLifespan};
use fgbudget_webui_provider_backend::Write;

use crate::draft::DocumentDraft;

#[component]
pub(crate) fn TitleField(draft: Signal<DocumentDraft>, write: Write) -> Element {
    let mut draft = draft;
    rsx! {
        Field { label: "Title", for_id: "reference-title",
            TextInput {
                id: "reference-title",
                value: draft().title,
                oninput: move |text: String| {
                    write.clear();
                    draft.write().title = text;
                },
            }
        }
    }
}

/// How long a document is used, with the day when it is kept until one.
#[component]
pub(crate) fn LifespanFields(draft: Signal<DocumentDraft>, today: Date, write: Write) -> Element {
    let mut draft = draft;
    let current = draft();
    let choices = ReferenceLifespan::ALL.map(|lifespan| (lifespan.as_str(), lifespan.label()));
    let hint = match current.lifespan {
        ReferenceLifespan::Job => "Used by one job, then kept as done until it is cleaned up.",
        ReferenceLifespan::Until => "Used through the day you pick, then no longer.",
        ReferenceLifespan::Forever => "Used until you delete it.",
    };
    rsx! {
        div { class: "field",
            span { class: "lab", "Keep it" }
            Segmented {
                label: "Keep it",
                options: options(choices),
                value: current.lifespan.as_str(),
                onchange: move |key: String| {
                    write.clear();
                    let found = ReferenceLifespan::ALL.into_iter().find(|held| held.as_str() == key);
                    let mut current = draft.write();
                    current.lifespan = found.unwrap_or_default();
                    // A day is asked for only now; it starts as today rather than blank.
                    if current.lifespan == ReferenceLifespan::Until && current.until.is_empty() {
                        current.until = today.to_string();
                    }
                },
            }
            p { class: "hint", id: "reference-lifespan-hint", "{hint}" }
        }
        if current.lifespan == ReferenceLifespan::Until {
            Field { label: "Last day used", for_id: "reference-until",
                TextInput {
                    id: "reference-until",
                    kind: "date",
                    value: current.until.clone(),
                    oninput: move |text: String| {
                        write.clear();
                        draft.write().until = text;
                    },
                }
            }
        }
    }
}

/// The words in a payee that make a question about it carry this document.
#[component]
pub(crate) fn TermsField(draft: Signal<DocumentDraft>, write: Write) -> Element {
    let mut draft = draft;
    rsx! {
        Field { label: "Use it for payees with", for_id: "reference-terms",
            TextInput {
                id: "reference-terms",
                value: draft().terms,
                placeholder: "parcelbay, corner garden",
                oninput: move |text: String| {
                    write.clear();
                    draft.write().terms = text;
                },
            }
        }
        p { class: "hint", "Separate terms with commas. With none, only jobs use it." }
    }
}
