use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, IconButton, Tag};
use fgbudget_webui_model::{ReferenceDetail, ReferenceSource, ReferenceSummary};
use fgbudget_webui_money::grouped;
use fgbudget_webui_provider_backend::use_api;

use crate::document::Open;
use crate::words::{is_runnable, state_tone};

/// One figure of the head: what it is over its value.
#[component]
fn Figure(
    #[props(into)] label: String,
    #[props(into)] id: String,
    #[props(into)] value: String,
) -> Element {
    rsx! {
        div {
            span { "{label}" }
            span { id: "{id}", class: "trunc", "{value}" }
        }
    }
}

/// A document's top: its title and state, how long it is used, what a job and a question
/// read of it, and what a writer can do: run a job, edit it, delete it.
#[component]
pub(crate) fn Head(
    detail: ReferenceDetail,
    summary: ReferenceSummary,
    onopen: EventHandler<Open>,
) -> Element {
    let can_write = use_api().is_writer();
    let document = detail.document.clone();
    let tone = state_tone(document.state);
    let source = match (document.source, document.file_name.clone()) {
        (ReferenceSource::Upload, Some(name)) => name,
        _ => "Pasted".to_owned(),
    };
    let terms = match document.context_terms.is_empty() {
        true => "Jobs only".to_owned(),
        false => document.context_terms.join(", "),
    };
    let can_run = can_write && is_runnable(&document, summary.is_proposals_on);
    rsx! {
        section { class: "band rhead", "aria-label": "{document.title}",
            div {
                div { class: "lbl", "Reference document" }
                h1 { class: "cattl", id: "reference-title-shown", "{document.title}" }
                div { class: "rtags",
                    Tag { tone, "{document.state.label()}" }
                    span { class: "hint", id: "reference-lifespan", "{document.lifespan_words()}" }
                }
            }
            if can_write {
                div { class: "rha",
                    IconButton { icon: Icon::Edit, label: "Edit {document.title}", onclick: move |_| onopen.call(Open::Edit) }
                    IconButton { icon: Icon::Trash, label: "Delete {document.title}", onclick: move |_| onopen.call(Open::Delete) }
                }
            }
            div { class: "rfig",
                Figure { label: "Characters", id: "reference-chars", value: grouped(u64::from(document.chars)) }
                Figure { label: "Purchase lines", id: "reference-entries", value: grouped(u64::from(detail.entries)) }
                Figure { label: "Passages", id: "reference-passages", value: grouped(u64::from(detail.passages)) }
                Figure { label: "From", id: "reference-source", value: source }
                Figure { label: "Context for", id: "reference-terms-shown", value: terms }
            }
            if can_run {
                div { class: "macts",
                    Button { icon: Icon::Bolt, id: "reference-run", onclick: move |_| onopen.call(Open::Job), "Run a job" }
                }
            } else if can_write && !document.state.is_used() {
                p { class: "hint rnote", "It is no longer used. Edit it to give it a new lifespan." }
            }
            if can_write && document.state.is_used() && !summary.is_proposals_on {
                p { class: "hint rnote", "A job files proposals, and proposals are off on this server." }
            }
        }
    }
}
