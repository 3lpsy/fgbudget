use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, Field, FormProblem, Sheet};
use fgbudget_webui_model::{REFERENCE_FILE_TYPES, ReferenceDetail};
use fgbudget_webui_provider_backend::{ToastAction, use_api, use_write};
use fgbudget_webui_sitemap::path;

use crate::draft::{DocumentDraft, is_text_file};
use crate::fields::{LifespanFields, TermsField, TitleField};

/// A file's bytes may be up to four for each character a document holds.
const BYTES_PER_CHAR: u64 = 4;

/// Files open as editable text before the document is added.
#[component]
pub(crate) fn AddSheet(max_chars: u32, max_pdf_bytes: u32, onclose: EventHandler<()>) -> Element {
    let (api, write) = (use_api(), use_write());
    let today = api.clock().today;
    let nav = use_navigator();
    let mut draft = use_signal(DocumentDraft::default);
    let mut reading = use_signal(|| false);
    let save = use_callback(move |()| {
        if reading() {
            return;
        }
        let input = match draft.peek().input(today, max_chars) {
            Ok(input) => input,
            Err(why) => return write.refuse(why),
        };
        let backend = api.backend();
        write.submit(
            async move { backend.add_reference(input).await },
            move |made: &ReferenceDetail| {
                let id = made.document.id.clone();
                let open = ToastAction::new("Open", move || {
                    let _ = nav.push(NavigationTarget::Internal(path::reference(&id)));
                });
                api.offer(format!("Added {}", made.document.title), open);
                String::new()
            },
            onclose,
        );
    });
    let onfile = move |event: FormEvent| {
        let Some(file) = event.files().into_iter().next() else {
            return;
        };
        let name = file.name();
        write.clear();
        let pdf = max_pdf_bytes > 0 && name.to_ascii_lowercase().ends_with(".pdf");
        if !pdf && !is_text_file(&name) {
            return write.refuse(if max_pdf_bytes > 0 {
                "Choose a .txt, .csv, .tsv or .pdf file"
            } else {
                "Choose a .txt, .csv or .tsv file"
            });
        }
        if pdf && file.size() > u64::from(max_pdf_bytes) {
            return write.refuse("Choose a PDF up to 4 MiB");
        }
        if !pdf && file.size() > u64::from(max_chars) * BYTES_PER_CHAR {
            return write.refuse(format!("A document holds {max_chars} characters at most"));
        }
        reading.set(true);
        let backend = api.backend();
        spawn(async move {
            let text = if pdf {
                match file.read_bytes().await {
                    Ok(bytes) => backend
                        .reference_pdf_text(bytes.to_vec())
                        .await
                        .map_err(|e| e.to_string()),
                    Err(_) => Err("The PDF could not be read".to_owned()),
                }
            } else {
                file.read_string()
                    .await
                    .map_err(|_| "The file could not be read as text".to_owned())
            };
            reading.set(false);
            match text {
                Ok(text) => {
                    let mut current = draft.write();
                    if current.title.trim().is_empty() {
                        current.title = name
                            .rsplit_once('.')
                            .map_or(name.as_str(), |(stem, _)| stem)
                            .to_owned();
                    }
                    current.text = text;
                    current.file_name = Some(name);
                }
                Err(message) => write.refuse(message),
            }
        });
    };
    let current = draft();
    let chars = current.text.chars().count();
    let accept = if max_pdf_bytes > 0 {
        ".txt,.csv,.tsv,.pdf,text/plain,text/csv,application/pdf"
    } else {
        REFERENCE_FILE_TYPES
    };
    let file_label = if reading() {
        "Reading file…".to_owned()
    } else if let Some(name) = &current.file_name {
        format!("{name} · {chars} characters")
    } else {
        format!("{chars} of {max_chars} characters")
    };
    rsx! {
        Sheet { title: "Add reference data", onclose,
            div { class: "rform",
                TitleField { draft, write }
                Field { label: "Text", for_id: "reference-text",
                    div { class: "inp area",
                        textarea {
                            id: "reference-text",
                            rows: "8",
                            disabled: reading(),
                            value: "{current.text}",
                            oninput: move |event| {
                                write.clear();
                                let mut current = draft.write();
                                current.text = event.value();
                                current.file_name = None;
                            },
                        }
                    }
                }
                div { class: "rfile",
                    input {
                        id: "reference-file",
                        class: "vh",
                        r#type: "file",
                        accept,
                        disabled: reading(),
                        onchange: onfile,
                    }
                    label { class: "btn q", r#for: "reference-file", "Choose a file" }
                    span { class: "hint trunc", id: "reference-file-name", aria_live: "polite",
                        "{file_label}"
                    }
                }
                LifespanFields { draft, today, write }
                TermsField { draft, write }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy() || reading(), id: "reference-save", onclick: move |_| save.call(()), "Add" }
            }
        }
    }
}
