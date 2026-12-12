use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{EmptyState, Section, Stale};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_sitemap::path;

use crate::choices::use_choices;
use crate::edit::{DeleteSheet, EditSheet};
use crate::head::Head;
use crate::job_sheet::JobSheet;
use crate::page::waiting;
use crate::rows::JobRow;

/// The sheet open over the document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Open {
    Edit,
    Job,
    Delete,
}

/// `/reference/:id`: one document, what a job and a question read of it, and its jobs. The
/// text is a person's own and is shown as text, never as markup.
#[component]
pub fn ReferenceDocumentPage(id: String) -> Element {
    let nav = use_navigator();
    let asked = id.clone();
    let mut detail = use_backend_resource(move |backend| {
        let id = asked.clone();
        async move { backend.reference_document(&id).await }
    });
    let summary = use_backend_resource(|backend| async move { backend.reference_summary().await });
    let choices = use_choices();
    let mut open = use_signal(|| None::<Open>);
    let close = use_callback(move |()| open.set(None));
    let leave = use_callback(move |()| {
        open.set(None);
        let _ = nav.replace(NavigationTarget::Internal(path::REFERENCE.to_owned()));
    });
    let retry = use_callback(move |()| detail.restart());
    let stale = detail.reload_error();
    let state = detail.state();
    if let ResourceState::Failed(error) = &state
        && error.is_not_found()
    {
        return rsx! {
            div { class: "page refp",
                EmptyState { icon: Icon::Search, title: "No such document", text: "It may have been deleted or cleaned up.",
                    Link { class: "btn", to: path::REFERENCE, "All documents" }
                }
            }
        };
    }
    if let Some(shown) = waiting(&state, retry) {
        return rsx! {
            div { class: "page refp", {shown} }
        };
    }
    let ResourceState::Ready(found) = state else {
        return rsx! {};
    };
    let summary = match summary.state() {
        ResourceState::Ready(summary) => summary,
        _ => Default::default(),
    };
    let document = found.document.clone();
    rsx! {
        div { class: "page refp",
            p { class: "catk",
                Link { class: "link", to: path::REFERENCE, "All documents" }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Head { detail: found.clone(), summary: summary.clone(), onopen: move |sheet: Open| open.set(Some(sheet)) }
            Section { title: "Jobs", total: "{found.jobs.len()}",
                if found.jobs.is_empty() {
                    p { class: "body hint", id: "reference-no-jobs", "No job has run over it yet." }
                }
                for job in found.jobs.clone() {
                    JobRow { key: "{job.id}", job }
                }
            }
            Section { title: "Text",
                pre { class: "mtext", id: "reference-text-shown", "{found.text}" }
            }
            match open() {
                Some(Open::Edit) => rsx! {
                    EditSheet { document: document.clone(), onclose: close }
                },
                Some(Open::Job) => rsx! {
                    JobSheet { document: document.clone(), is_model_on: summary.is_model_on, choices, onclose: close }
                },
                Some(Open::Delete) => rsx! {
                    DeleteSheet { document: document.clone(), onclose: close, ondeleted: leave }
                },
                None => rsx! {},
            }
        }
    }
}
