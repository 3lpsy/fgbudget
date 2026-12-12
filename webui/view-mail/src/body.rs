use dioxus::prelude::*;
use fgbudget_webui_component_kit::Section;
use fgbudget_webui_model::{MailAttachment, MailDetail, size_words};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

/// One file: a download while its bytes are kept, else only its name.
#[component]
fn AttachmentRow(id: String, attachment: MailAttachment) -> Element {
    let backend = use_api().backend();
    let size = size_words(attachment.size);
    if !attachment.is_kept {
        return rsx! {
            div { class: "rw one",
                span { class: "p trunc", "{attachment.name}" }
                span { class: "r", "Not kept" }
            }
        };
    }
    let href = backend.mail_attachment_href(&id, attachment.index);
    rsx! {
        a { class: "rw one", href: "{href}", "download": "{attachment.name}",
            span { class: "p trunc link", "{attachment.name}" }
            span { class: "r", "{size}" }
        }
    }
}

/// What was bought, the files that came with it, and the message as text. The text is the
/// sender's own and is never read as markup.
#[component]
pub(crate) fn Body(detail: MailDetail) -> Element {
    let id = detail.message.id.clone();
    rsx! {
        if !detail.lines.is_empty() {
            Section { title: "Lines", total: "{detail.lines.len()}",
                for (index, line) in detail.lines.iter().enumerate() {
                    div { key: "{index}", class: "rw one",
                        span { class: "p trunc", "{line.text}" }
                        span { class: "r", "{amount(line.amount)}" }
                    }
                }
            }
        }
        if !detail.attachments.is_empty() {
            Section { title: "Files", total: "{detail.attachments.len()}",
                for attachment in detail.attachments.clone() {
                    AttachmentRow { key: "{attachment.index}", id: id.clone(), attachment }
                }
            }
        }
        Section { title: "Text",
            match detail.text.clone() {
                Some(text) => rsx! {
                    pre { class: "mtext", id: "mail-text", "{text}" }
                },
                None => rsx! {
                    p { class: "body hint", id: "mail-text", "No text is kept." }
                },
            }
        }
    }
}
