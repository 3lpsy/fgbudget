use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{ErrorState, FormProblem, Sheet, Skeleton};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{MergeCandidate, MergeKind, Transaction};
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::rows::{MergeSide, off_line};
use super::undo::{linked_toast, merged_toast};

/// How two are merged when the list of likely matches does not hold the other one.
const BY_HAND: &str = "To pick one yourself, close this, press Select above the list (or press and hold a row), choose the two and press Merge.";

/// The candidates of one kind, one row each. A press hands its id and kind to `onpick`.
#[component]
fn Candidates(
    #[props(into)] label: String,
    items: Vec<MergeCandidate>,
    is_busy: bool,
    onpick: EventHandler<(String, MergeKind)>,
) -> Element {
    rsx! {
        div { class: "pick", role: "list", "aria-label": "{label}",
            for candidate in items {
                button {
                    key: "{candidate.transaction.id}",
                    class: "rw",
                    r#type: "button",
                    role: "listitem",
                    disabled: is_busy,
                    onclick: {
                        let picked = (candidate.transaction.id.clone(), candidate.link);
                        move |_| onpick.call(picked.clone())
                    },
                    MergeSide {
                        off: off_line(&candidate),
                        transaction: candidate.transaction.clone(),
                        source: candidate.source,
                        is_counterpart: candidate.counterpart,
                        is_other_account: candidate.link == MergeKind::Transfer,
                    }
                }
            }
        }
    }
}

/// What may be the same purchase as `transaction`, likeliest first, and what may be the other
/// half of one transfer. One press merges the first kind in and links the second.
#[component]
pub(crate) fn MergeSheet(transaction: Transaction, onclose: EventHandler<()>) -> Element {
    let (api, write) = (use_api(), use_write());
    let asked_id = transaction.id.clone();
    let mut candidates = use_backend_resource(move |backend| {
        let id = asked_id.clone();
        async move { backend.merge_candidates(&id).await }
    });
    let kept_id = transaction.id.clone();
    let merge = use_callback(move |(other_id, link): (String, MergeKind)| {
        let (backend, id) = (api.backend(), kept_id.clone());
        let is_link = link == MergeKind::Transfer;
        write.submit(
            async move {
                if is_link {
                    backend.link_transfer(&id, &other_id).await
                } else {
                    backend.merge_transactions(&id, &other_id).await
                }
            },
            move |kept: &Transaction| {
                if is_link {
                    linked_toast(api, kept.id.clone());
                } else {
                    merged_toast(api, kept.id.clone());
                }
                String::new()
            },
            onclose,
        );
    });
    rsx! {
        Sheet { title: "Merge with", onclose,
            p { class: "hint", "This one stays. Press the one that is the same purchase." }
            div { class: "pick",
                div { class: "rw", MergeSide { transaction } }
            }
            match candidates.state() {
                ResourceState::Loading => rsx! {
                    Skeleton { rows: 3 }
                },
                ResourceState::Failed(error) => rsx! {
                    ErrorState { message: error.to_string(), onretry: move |()| candidates.restart() }
                },
                ResourceState::Ready(found) if found.items.is_empty() => rsx! {
                    p { class: "body", id: "merge-none",
                        b { "No likely matches." }
                        " {BY_HAND}"
                    }
                },
                ResourceState::Ready(found) => {
                    let (halves, same): (Vec<MergeCandidate>, Vec<MergeCandidate>) = found
                        .items
                        .into_iter()
                        .partition(|candidate| candidate.link == MergeKind::Transfer);
                    rsx! {
                        if !same.is_empty() {
                            Candidates { label: "Likely the same", items: same.clone(), is_busy: write.is_busy(), onpick: merge }
                        }
                        if !halves.is_empty() {
                            h3 { class: "linkhead", id: "merge-transfers",
                                Glyph { icon: Icon::Swap, size: IconSize::Small }
                                "These may be one transfer"
                            }
                            p { class: "hint", "Money out of one account and into another. A press links the two; both stay." }
                            Candidates { label: "May be one transfer", items: halves.clone(), is_busy: write.is_busy(), onpick: merge }
                        }
                        p { class: "hint", id: "merge-by-hand", "Not here? {BY_HAND}" }
                    }
                }
            }
            FormProblem { text: write.problem() }
        }
    }
}
