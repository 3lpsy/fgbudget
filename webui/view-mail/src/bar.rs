use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem, Sheet};
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_model::{Id, MailBulkAction, MailBulkDone, MailBulkInput, MailMessage};
use fgbudget_webui_provider_backend::{Api, ToastAction, use_api, use_write};

use crate::words::{bulk_words, delete_words, is_ignorable, is_rereadable, messages_words};

/// Sends one bulk action and says how it went. An ignore offers its undo: a restore of
/// exactly the messages it changed.
pub(crate) fn send_bulk(api: Api, ids: Vec<Id>, action: MailBulkAction) {
    let backend = api.backend();
    let input = MailBulkInput {
        ids: ids.clone(),
        action,
    };
    api.run(
        async move { backend.bulk_mail(input).await },
        move |done: MailBulkDone| {
            let said = bulk_words(action, &done);
            let back = done.changed_of(&ids);
            if action != MailBulkAction::Ignore || back.is_empty() {
                return api.toast(said);
            }
            let undo = ToastAction::new("Undo", move || {
                let backend = api.backend();
                let input = MailBulkInput {
                    ids: back.clone(),
                    action: MailBulkAction::Restore,
                };
                api.run(async move { backend.bulk_mail(input).await }, move |_| {
                    api.toast("Undone")
                });
            });
            api.offer(said, undo);
        },
    );
}

/// The question before messages are deleted, which cannot be taken back.
#[component]
pub(crate) fn DeleteSheet(
    ids: Vec<Id>,
    onclose: EventHandler<()>,
    /// After the delete: what showed them has nothing left to show.
    ondeleted: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let count = ids.len();
    let delete = move |_| {
        let backend = api.backend();
        let input = MailBulkInput {
            ids: ids.clone(),
            action: MailBulkAction::Delete,
        };
        write.submit(
            async move { backend.bulk_mail(input).await },
            |done| bulk_words(MailBulkAction::Delete, done),
            ondeleted,
        );
    };
    rsx! {
        Sheet { title: "Delete {messages_words(count)}?", onclose,
            p { class: "hint", "Their text and files go too. The transactions stay." }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, onclick: move |_| onclose.call(()), "Keep" }
                Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), onclick: delete, "{delete_words(count)}" }
            }
        }
    }
}

/// Over the list while messages are selected: how many, all shown, and Ignore, Run again
/// and Delete for the ones each fits. Delete asks first.
#[component]
pub(crate) fn MailBar(selection: Selection, shown: Vec<MailMessage>) -> Element {
    let api = use_api();
    let mut deleting = use_signal(|| None::<Vec<Id>>);
    let can_write = api.is_writer();
    use_hook(move || selection.set_listed(can_write));
    use_drop(move || selection.set_listed(false));
    let finish = use_callback(move |()| {
        deleting.set(None);
        selection.set_picking(false);
    });
    if !can_write || !selection.is_picking() {
        return rsx! {};
    }
    let ids: Vec<Id> = shown.iter().map(|message| message.id.clone()).collect();
    selection.set_order(ids.clone());
    let picked = selection.picked();
    let chosen: Vec<&MailMessage> = shown
        .iter()
        .filter(|message| picked.contains(&message.id))
        .collect();
    let ignorable: Vec<Id> = chosen
        .iter()
        .filter(|message| is_ignorable(message))
        .map(|message| message.id.clone())
        .collect();
    let rereadable: Vec<Id> = chosen
        .iter()
        .filter(|message| is_rereadable(message))
        .map(|message| message.id.clone())
        .collect();
    let count = picked.len();
    rsx! {
        div { class: "pickbar", role: "region", "aria-label": "Selected messages",
            div { class: "pb",
                span { id: "mail-sel-count", role: "status",
                    if count == 0 { "Select messages" } else { "{count} selected" }
                }
                Button { kind: ButtonKind::Quiet, onclick: move |_| selection.pick_all(ids.clone()), "All shown" }
                Button { kind: ButtonKind::Quiet, onclick: move |_| selection.set_picking(false), "Done" }
            }
            if count > 0 {
                div { class: "pa",
                    if !ignorable.is_empty() {
                        Button {
                            kind: ButtonKind::Quiet,
                            onclick: move |_| {
                                send_bulk(api, ignorable.clone(), MailBulkAction::Ignore);
                                selection.set_picking(false);
                            },
                            "Ignore"
                        }
                    }
                    if !rereadable.is_empty() {
                        Button {
                            kind: ButtonKind::Quiet,
                            onclick: move |_| {
                                send_bulk(api, rereadable.clone(), MailBulkAction::Reprocess);
                                selection.set_picking(false);
                            },
                            "Run again"
                        }
                    }
                    Button { kind: ButtonKind::Remove, onclick: move |_| deleting.set(Some(picked.clone())), "Delete" }
                }
            }
        }
        if let Some(ids) = deleting() {
            DeleteSheet { ids, onclose: move |()| deleting.set(None), ondeleted: finish }
        }
    }
}
