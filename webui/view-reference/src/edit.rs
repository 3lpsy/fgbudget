use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem, Sheet};
use fgbudget_webui_model::ReferenceDocument;
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::draft::DocumentDraft;
use crate::fields::{LifespanFields, TermsField, TitleField};

/// The title, the lifespan and the terms of a kept document. A new lifespan uses a done or
/// expired document again.
#[component]
pub(crate) fn EditSheet(document: ReferenceDocument, onclose: EventHandler<()>) -> Element {
    let (api, write) = (use_api(), use_write());
    let today = api.clock().today;
    let draft = use_signal(|| DocumentDraft::of(&document));
    let kept = document.clone();
    let save = use_callback(move |()| {
        let patch = match draft.peek().patch(&kept, today) {
            Ok(patch) => patch,
            Err(why) => return write.refuse(why),
        };
        let (backend, id) = (api.backend(), kept.id.clone());
        write.submit(
            async move { backend.update_reference(&id, patch).await },
            |_| "Saved".to_owned(),
            onclose,
        );
    });
    rsx! {
        Sheet { title: "Edit {document.title}", onclose,
            div { class: "rform",
                TitleField { draft, write }
                LifespanFields { draft, today, write }
                TermsField { draft, write }
            }
            if !document.state.is_used() {
                p { class: "hint", "Saving uses it again for the lifespan above." }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), id: "reference-edit-save", onclick: move |_| save.call(()), "Save" }
            }
        }
    }
}

/// The question before a document is deleted, with its jobs. Proposals it filed stay.
#[component]
pub(crate) fn DeleteSheet(
    document: ReferenceDocument,
    onclose: EventHandler<()>,
    /// After the delete: the page that showed it has nothing left to show.
    ondeleted: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let (id, title) = (document.id.clone(), document.title.clone());
    let delete = move |_| {
        let (backend, id, title) = (api.backend(), id.clone(), title.clone());
        write.submit(
            async move { backend.delete_reference(&id).await },
            move |_| format!("Deleted {title}"),
            ondeleted,
        );
    };
    rsx! {
        Sheet { title: "Delete {document.title}?", onclose,
            p { class: "hint", "Its text and its jobs go. Proposals it filed stay until they are decided." }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, onclick: move |_| onclose.call(()), "Keep" }
                Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), id: "reference-delete", onclick: delete, "Delete" }
            }
        }
    }
}
