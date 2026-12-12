use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, Field, FormProblem, Sheet, TextInput};
use fgbudget_webui_model::{MailDetail, MailStoreInput};
use fgbudget_webui_provider_backend::{ToastAction, use_api, use_write};
use fgbudget_webui_sitemap::path;

use crate::words::state_words;

const MOST_TEXT: usize = 100_000;

/// What the form holds, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PasteDraft {
    pub subject: String,
    pub sender: String,
    pub text: String,
}

impl PasteDraft {
    /// The message as the server takes it, or why not.
    pub fn input(&self) -> Result<MailStoreInput, &'static str> {
        let text = self.text.trim();
        if text.is_empty() {
            return Err("Paste the message's text");
        }
        if text.chars().count() > MOST_TEXT {
            return Err("The text is 100,000 characters at most");
        }
        let sender = self.sender.trim();
        if !sender.is_empty() && (!sender.contains('@') || sender.contains(char::is_whitespace)) {
            return Err("A sender is one email address");
        }
        Ok(MailStoreInput {
            subject: self.subject.trim().to_owned(),
            sender: Some(sender.to_owned()).filter(|sender| !sender.is_empty()),
            text: text.to_owned(),
        })
    }
}

/// A message a person copied from somewhere, read at once as forwarded mail is. The toast
/// says what became of it and opens it.
#[component]
pub(crate) fn PasteSheet(onclose: EventHandler<()>) -> Element {
    let (api, write) = (use_api(), use_write());
    let nav = use_navigator();
    let mut draft = use_signal(PasteDraft::default);
    let save = use_callback(move |()| {
        let input = match draft.peek().input() {
            Ok(input) => input,
            Err(why) => return write.refuse(why),
        };
        let backend = api.backend();
        write.submit(
            async move { backend.paste_mail(input).await },
            move |made: &MailDetail| {
                let id = made.message.id.clone();
                let open = ToastAction::new("Open", move || {
                    let _ = nav.push(path::mail(&id));
                });
                api.offer(format!("Read: {}", state_words(&made.message)), open);
                String::new()
            },
            onclose,
        );
    });
    let current = draft();
    rsx! {
        Sheet { title: "Paste a message", onclose,
            div { class: "mform",
                Field { label: "Subject", for_id: "paste-subject",
                    TextInput {
                        id: "paste-subject",
                        value: current.subject.clone(),
                        oninput: move |text: String| {
                            write.clear();
                            draft.write().subject = text;
                        },
                    }
                }
                Field { label: "Sender", for_id: "paste-sender",
                    TextInput {
                        id: "paste-sender",
                        kind: "email",
                        value: current.sender.clone(),
                        oninput: move |text: String| {
                            write.clear();
                            draft.write().sender = text;
                        },
                    }
                }
                Field { label: "Text", for_id: "paste-text",
                    div { class: "inp area",
                        textarea {
                            id: "paste-text",
                            rows: "8",
                            value: "{current.text}",
                            oninput: move |event| {
                                write.clear();
                                draft.write().text = event.value();
                            },
                        }
                    }
                }
            }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Read it" }
            }
        }
    }
}
