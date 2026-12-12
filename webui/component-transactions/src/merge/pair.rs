use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem};
use fgbudget_webui_model::{InboxCounts, MergeKind, Resolution, Transaction};
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::rows::MergeSide;
use super::undo::{linked_toast, merged_toast};

/// The two transactions an inbox item takes for one purchase, as the merge sheet shows a
/// pair: merge them, with the same undo, or say they are two.
#[component]
pub fn MergePair(
    inbox_id: String,
    transaction: Transaction,
    other: Transaction,
    /// `Transfer`: the answer links the two as one transfer and says so.
    #[props(default)]
    link: MergeKind,
) -> Element {
    let is_transfer = link == MergeKind::Transfer;
    let (api, write) = (use_api(), use_write());
    let kept_id = transaction.id.clone();
    let mut is_merge_asked = use_signal(|| false);
    // The item leaves the inbox with the answer; nothing here has to close.
    let stay = use_callback(|()| {});
    let answer = use_callback(move |resolution: Resolution| {
        let (backend, id, kept) = (api.backend(), inbox_id.clone(), kept_id.clone());
        let is_merge = resolution == Resolution::Merge;
        is_merge_asked.set(is_merge);
        write.submit(
            async move { backend.resolve_inbox(&id, resolution).await },
            move |counts: &InboxCounts| {
                api.know_inbox_counts(*counts);
                if is_merge && is_transfer {
                    linked_toast(api, kept);
                    String::new()
                } else if is_merge {
                    merged_toast(api, kept);
                    String::new()
                } else {
                    "Kept both".to_owned()
                }
            },
            stay,
        );
    });
    let is_merging = write.is_busy() && is_merge_asked();
    let is_keeping = write.is_busy() && !is_merging;
    rsx! {
        div { class: "pick", role: "list", "aria-label": "The two transactions",
            div { class: "rw", role: "listitem", MergeSide { transaction } }
            div { class: "rw", role: "listitem", MergeSide { transaction: other } }
        }
        FormProblem { text: write.problem() }
        div { class: "acts",
            Button { is_busy: is_merging, is_disabled: is_keeping, onclick: move |_| answer.call(Resolution::Merge),
                if is_transfer { "Link as transfer" } else { "Merge" }
            }
            Button { kind: ButtonKind::Quiet, is_busy: is_keeping, is_disabled: is_merging, onclick: move |_| answer.call(Resolution::KeepBoth),
                if is_transfer { "Not a transfer" } else { "Not a duplicate" }
            }
        }
    }
}
