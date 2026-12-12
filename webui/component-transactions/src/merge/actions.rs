use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem, Tag};
use fgbudget_webui_model::{MergeKind, Merged, SplitApart, Transaction};
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::state::use_merger;
use super::undo::{UNLINKED, back_line};

/// What Split apart does, in one line, and why it is switched off when it is.
pub(crate) fn split_line(merged: Merged) -> String {
    if !merged.can_split {
        return "It cannot be split apart while it is reconciled or its account is closed."
            .to_owned();
    }
    if merged.kind == MergeKind::Transfer {
        return "Split apart makes these two separate transactions again.".to_owned();
    }
    match merged.count {
        0 | 1 => {
            "Split apart brings back the transaction that was merged into this one.".to_owned()
        }
        count => format!(
            "{count} transactions were merged into this one. Split apart brings them back one at a time, the newest merge first."
        ),
    }
}

/// The transaction sheet's merge actions: find what it duplicates or is the other half of,
/// and take the newest merge or link apart again when one stands on it.
#[component]
pub(crate) fn MergeActions(
    transaction: Transaction,
    /// The form holds changes that are not saved: Merge with saves them first.
    is_edited: bool,
    onsave: EventHandler<()>,
    onclose: EventHandler<()>,
) -> Element {
    let (api, merger, write) = (use_api(), use_merger(), use_write());
    let merged = transaction.merged;
    let id = transaction.id.clone();
    let is_link = merged.is_some_and(|merged| merged.kind == MergeKind::Transfer);
    let split = move |_| {
        let (backend, id) = (api.backend(), id.clone());
        write.submit(
            async move { backend.split_apart(&id).await },
            move |apart: &SplitApart| {
                if is_link {
                    if apart.kept.is_some() {
                        UNLINKED.to_owned()
                    } else {
                        "Transfer undone. Original transaction restored".to_owned()
                    }
                } else {
                    back_line(apart)
                }
            },
            onclose,
        );
    };
    rsx! {
        div { class: "foot",
            Button {
                kind: ButtonKind::Quiet,
                icon: Icon::Duplicate,
                is_disabled: write.is_busy(),
                onclick: move |_| {
                    if is_edited {
                        onsave.call(());
                    } else {
                        merger.offer(transaction.clone());
                        onclose.call(());
                    }
                },
                if is_edited { "Save, then merge with\u{2026}" } else { "Merge with\u{2026}" }
            }
        }
        if let Some(merged) = merged {
            div { class: "apart merged",
                p { class: "hint", id: "split-apart-hint",
                    Tag { if is_link { "Linked as a transfer" } else { "Merged" } }
                    " {split_line(merged)}"
                }
                FormProblem { text: write.problem() }
                Button { kind: ButtonKind::Quiet, icon: Icon::Split, is_disabled: !merged.can_split, is_busy: write.is_busy(), onclick: split, "Split apart" }
            }
        }
    }
}
