use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Field, FormProblem};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{MAX_DETAILS_CHARS, Transaction};
use fgbudget_webui_provider_backend::{use_api, use_write};
use fgbudget_webui_sitemap::path;

const FIELD_ID: &str = "transaction-details";

/// A saved transaction's tie to received mail, inside its sheet: the message it came from and
/// its details, saved on their own. Nothing while the feature is off.
#[component]
pub fn TransactionMail(transaction: Transaction) -> Element {
    let api = use_api();
    let write = use_write();
    let id = transaction.id.clone();
    // `None` while mail is off, so a server without it is asked nothing more.
    let details = use_backend_resource(move |backend| {
        let id = id.clone();
        async move {
            let about = backend.about().await?;
            if !about.features.mail {
                return Ok(None);
            }
            backend.transaction_details(&id).await.map(Some)
        }
    });
    let mut draft = use_signal(|| None::<String>);
    let saved = use_callback(move |()| draft.set(None));
    let transaction_id = transaction.id.clone();
    let save = use_callback(move |()| {
        let Some(text) = draft.peek().clone() else {
            return;
        };
        if text.chars().count() > MAX_DETAILS_CHARS {
            write.refuse("Details are at most 20,000 characters");
            return;
        }
        let backend = api.backend();
        let id = transaction_id.clone();
        write.submit(
            async move { backend.set_transaction_details(&id, text).await },
            |_| "Details saved".to_owned(),
            saved,
        );
    });
    let ResourceState::Ready(Some(found)) = details.state() else {
        return rsx! {};
    };
    let mail = found.mail_id.clone().or(transaction.mail_id.clone());
    let text = draft().unwrap_or_else(|| found.text.clone());
    let is_edited = draft().is_some_and(|typed| typed != found.text);
    let can_write = api.is_writer();
    rsx! {
        div { class: "txmail",
            if let Some(mail) = mail {
                div { class: "apart",
                    Link { class: "link", to: path::mail(&mail), "Received mail" }
                }
            }
            if can_write || !found.text.is_empty() {
                Field { label: "Details", for_id: FIELD_ID,
                    div { class: "inp area",
                        textarea {
                            id: FIELD_ID,
                            rows: "4",
                            readonly: !can_write,
                            value: "{text}",
                            oninput: move |event| {
                                write.clear();
                                draft.set(Some(event.value()));
                            },
                        }
                    }
                }
            }
            FormProblem { text: write.problem() }
            if is_edited && can_write {
                div { class: "foot",
                    Button {
                        kind: ButtonKind::Quiet,
                        onclick: move |_| {
                            write.clear();
                            draft.set(None);
                        },
                        "Cancel"
                    }
                    Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save details" }
                }
            }
        }
    }
}
