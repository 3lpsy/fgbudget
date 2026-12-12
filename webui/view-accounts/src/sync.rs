use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_model::{BankConnection, SyncRequestState};
use fgbudget_webui_provider_backend::use_api;

use crate::refusal::toast_refusal;
use crate::sync_note::{Asked, SyncNote, newest_sync, sync_note};
use crate::write::put;

/// "Sync now": busy from the press until no bank is syncing any more. The request runs to
/// its end even if the page is left, and tells the shell to look for what it brings.
#[component]
pub(crate) fn SyncButton(
    asked: Signal<Option<Asked>>,
    connections: Vec<BankConnection>,
) -> Element {
    let api = use_api();
    let mut asked = asked;
    let note = sync_note(asked(), &connections, api.sync_looks(), api.clock().now);
    let before = newest_sync(&connections);
    rsx! {
        Button {
            kind: ButtonKind::Quiet,
            icon: Icon::Sync,
            is_busy: note == SyncNote::Syncing,
            onclick: move |_| {
                let backend = api.backend();
                asked.set(Some(Asked::Sent));
                spawn_forever(async move {
                    match backend.sync_bank().await {
                        Ok(request) => {
                            put(asked, Some(Asked::answered(request, before)));
                            if request.state != SyncRequestState::Waiting {
                                api.sync_asked();
                            }
                            api.changed();
                        }
                        Err(error) => {
                            put(asked, Some(Asked::Refused));
                            toast_refusal(api, &error);
                        }
                    }
                });
            },
            if note == SyncNote::Syncing { "Syncing\u{2026}" } else { "Sync now" }
        }
    }
}

/// The line under "Sync now": how the sync ended, or when the banks can be asked again. Once
/// shown its box never moves the rows: one line on a wide screen; on a narrow one two lines,
/// held from the first press or warning until the page is left, and none before.
#[component]
pub(crate) fn SyncLine(asked: Signal<Option<Asked>>, connections: Vec<BankConnection>) -> Element {
    let api = use_api();
    let asked = asked();
    let note = sync_note(asked, &connections, api.sync_looks(), api.clock().now);
    let (words, is_bad) = note.words();
    let tone = if is_bad { "body warn" } else { "body dim" };
    let held = if asked.is_some() || !words.is_empty() {
        " held"
    } else {
        ""
    };
    rsx! {
        p {
            class: "{tone}{held}",
            id: "sync-note",
            role: "status",
            title: "{words}",
            "{words}"
        }
    }
}
