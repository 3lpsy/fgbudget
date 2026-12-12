use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, FormProblem, IconButton, MenuItem, MoreMenu, Tag,
};
use fgbudget_webui_model::{MailBulkAction, MailBulkInput, MailDetail};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::bar::send_bulk;
use crate::detail::Open;
use crate::words::{
    is_ignorable, is_rereadable, is_restorable, received_words, reread_words, state_tone,
    state_words,
};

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

/// A message's top: its subject, who sent it and when, what became of it, and what a writer
/// can do: correct it, make or take back its transaction, run it again, make a rule, and the
/// rest under "...".
#[component]
pub(crate) fn Head(detail: MailDetail, onopen: EventHandler<Open>) -> Element {
    let api = use_api();
    let now = api.clock().now;
    let message = detail.message.clone();
    let id = message.id.clone();
    let made = id.clone();
    let make = use_callback(move |()| {
        let (backend, id) = (api.backend(), made.clone());
        api.run(
            async move { backend.create_from_mail(&id).await },
            move |_| api.toast("Transaction made"),
        );
    });
    let undone = id.clone();
    let undo = use_callback(move |()| {
        let (backend, id) = (api.backend(), undone.clone());
        api.run(async move { backend.undo_mail(&id).await }, move |_| {
            api.toast("Transaction deleted")
        });
    });
    let bulk_id = id.clone();
    let bulk = use_callback(move |action: MailBulkAction| {
        send_bulk(api, vec![bulk_id.clone()], action);
    });
    let ignore = use_callback(move |()| bulk.call(MailBulkAction::Ignore));
    let restore = use_callback(move |()| bulk.call(MailBulkAction::Restore));
    let write = use_write();
    let again = id.clone();
    // The server answers once the one message is read, so the button is busy until then.
    let reread = move |_| {
        let backend = api.backend();
        let input = MailBulkInput {
            ids: vec![again.clone()],
            action: MailBulkAction::Reprocess,
        };
        write.submit(
            async move { backend.bulk_mail(input).await },
            reread_words,
            EventHandler::default(),
        );
    };
    let delete = use_callback(move |()| onopen.call(Open::Delete));
    let mut menu = Vec::new();
    if is_ignorable(&message) {
        menu.push(MenuItem::new("Ignore", ignore));
    }
    if is_restorable(&message) {
        menu.push(MenuItem::new("Restore", restore));
    }
    menu.push(MenuItem::danger("Delete", delete));
    let can_write = api.is_writer();
    let is_waiting = message.state.is_waiting();
    let rule = detail
        .rule_name
        .clone()
        .unwrap_or_else(|| "None".to_owned());
    let sender = message
        .sender
        .clone()
        .unwrap_or_else(|| "Unknown".to_owned());
    rsx! {
        section { class: "band rhead mhead", "aria-label": "{message.subject}",
            div {
                div { class: "lbl", "{message.from_words()}" }
                h1 { class: "cattl", id: "mail-subject", "{message.subject}" }
                div { class: "rtags",
                    span { id: "mail-state",
                        Tag { tone: state_tone(message.state), "{state_words(&message)}" }
                    }
                }
            }
            if can_write {
                div { class: "rha",
                    IconButton { icon: Icon::Edit, label: "Edit what was read", onclick: move |_| onopen.call(Open::Edit) }
                    MoreMenu { label: "More for this message", items: menu }
                }
            }
            div { class: "rfig",
                Figure { label: "Received", id: "mail-received", value: received_words(&message, now) }
                Figure { label: "Sender", id: "mail-sender", value: sender }
                if let Some(forwarder) = message.forwarder.clone() {
                    Figure { label: "Forwarded by", id: "mail-forwarder", value: forwarder }
                }
                Figure { label: "Rule", id: "mail-rule", value: rule }
            }
            if can_write {
                div { class: "macts",
                    if is_waiting {
                        Button { onclick: move |_| make.call(()), "Make transaction" }
                    }
                    if detail.is_undoable {
                        Button { kind: ButtonKind::Quiet, onclick: move |_| undo.call(()), "Undo" }
                    }
                    Button { kind: ButtonKind::Quiet, icon: Icon::Bolt, onclick: move |_| onopen.call(Open::Rule), "Make a rule" }
                    if is_rereadable(&message) {
                        Button { id: "mail-run-again", kind: ButtonKind::Quiet, icon: Icon::Sync, is_busy: write.is_busy(), onclick: reread, "Run again" }
                    }
                    FormProblem { text: write.problem() }
                }
            }
        }
    }
}
