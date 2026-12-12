use dioxus::prelude::*;
use fgbudget_webui_clipboard::copy_text;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, Field, Sheet, TextInput, Toggle};
use fgbudget_webui_model::{ApiKeyCreated, ApiKeyInput, BackendError};
use fgbudget_webui_provider_backend::use_api;

use crate::words::key_name_problem;

/// Makes an API key. The form first; then the secret, shown this once with a way to copy it.
#[component]
pub(crate) fn MintSheet(onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let mut name = use_signal(String::new);
    let mut read_only = use_signal(|| true);
    let mut problem = use_signal(String::new);
    let mut is_busy = use_signal(|| false);
    let mut made = use_signal(|| None::<ApiKeyCreated>);
    let mut is_copied = use_signal(|| false);
    let mint = use_callback(move |()| {
        // Enter repeats while held and the button's busy guard does not cover it.
        if *is_busy.peek() {
            return;
        }
        if let Some(why) = key_name_problem(&name.peek()) {
            return problem.set(why.to_owned());
        }
        let input = ApiKeyInput {
            name: name.peek().trim().to_owned(),
            read_only: *read_only.peek(),
        };
        let backend = api.backend();
        is_busy.set(true);
        // The sheet stays open for the secret, so the answer lands in its own state.
        spawn(async move {
            match backend.create_api_key(input).await {
                Ok(created) => {
                    made.set(Some(created));
                    api.changed();
                }
                // Said under the name, which stays as typed. A lost session belongs to the gate.
                Err(BackendError::Unauthenticated) => {
                    api.handle_error(&BackendError::Unauthenticated);
                }
                Err(error) => problem.set(error.to_string()),
            }
            is_busy.set(false);
        });
    });
    if let Some(created) = made() {
        let secret = created.secret.clone();
        return rsx! {
            Sheet { title: "Key made", close_label: "Done", onclose,
                p { class: "hint", "Copy it now. It is not shown again." }
                code { class: "secret code", id: "key-secret", "{created.secret}" }
                p { class: "hint",
                    "{created.key.name}, "
                    if created.key.read_only { "read only" } else { "read and write" }
                }
                div { class: "foot",
                    Button {
                        kind: ButtonKind::Quiet,
                        icon: if is_copied() { Icon::Check } else { Icon::Copy },
                        onclick: move |_| {
                            let secret = secret.clone();
                            spawn(async move {
                                let copied = copy_text(&secret).await;
                                is_copied.set(copied);
                                if !copied {
                                    api.toast("Could not reach the clipboard. Select the key and copy it.");
                                }
                            });
                        },
                        if is_copied() { "Copied" } else { "Copy" }
                    }
                    Button { onclick: move |_| onclose.call(()), "Done" }
                }
            }
        };
    }
    rsx! {
        Sheet { title: "New API key", onclose,
            Field { label: "Name", for_id: "key-name", message: problem(),
                TextInput {
                    id: "key-name",
                    value: name(),
                    placeholder: "What will use it",
                    is_invalid: !problem().is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        problem.set(String::new());
                        name.set(typed);
                    },
                    onenter: move |()| mint.call(()),
                }
            }
            div { class: "fld",
                span { class: "lab", "Read only" }
                span { class: "dim", if read_only() { "Can look, cannot change" } else { "Can change the budget" } }
                Toggle { label: "Read only", is_on: read_only(), onchange: move |is_on| read_only.set(is_on) }
            }
            div { class: "foot",
                Button { is_busy: is_busy(), onclick: move |_| mint.call(()), "Make key" }
            }
        }
    }
}
