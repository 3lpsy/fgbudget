use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_model::{Proposal, ProposalBulkAction};
use fgbudget_webui_provider_backend::use_api;

use crate::proposal_confirm::Deciding;
use crate::proposal_words::decide_words;

/// Over the proposals: Select, a hold on a card or a press with a modifier selects cards,
/// and one decision then goes to every selected proposal, once the page has asked.
#[component]
pub(crate) fn ProposalBar(
    selection: Selection,
    /// The waiting proposals on screen, newest first.
    shown: Vec<Proposal>,
    onask: EventHandler<Deciding>,
) -> Element {
    let can_write = use_api().is_writer();
    use_hook(move || selection.set_listed(can_write));
    use_drop(move || selection.set_listed(false));
    let listed = shown.clone();
    let ask = use_callback(move |action: ProposalBulkAction| {
        let picked = selection.picked();
        let proposals = listed
            .iter()
            .filter(|proposal| picked.contains(&proposal.id))
            .cloned()
            .collect();
        onask.call(Deciding { proposals, action });
    });
    if !can_write {
        return rsx! {};
    }
    let ids: Vec<String> = shown.iter().map(|proposal| proposal.id.clone()).collect();
    selection.set_order(ids.clone());
    // A card that left the list is no longer selected.
    let count = selection
        .picked()
        .iter()
        .filter(|id| ids.contains(*id))
        .count();
    rsx! {
        if selection.is_picking() {
            div { class: "pickbar", role: "region", "aria-label": "Selected proposals",
                div { class: "pb",
                    span { id: "proposal-sel-count", role: "status",
                        if count == 0 { "Select proposals" } else if count == 1 { "1 proposal selected" } else { "{count} proposals selected" }
                    }
                    Button { kind: ButtonKind::Quiet, onclick: move |_| selection.pick_all(ids.clone()), "All shown" }
                    Button { kind: ButtonKind::Quiet, onclick: move |_| selection.set_picking(false), "Done" }
                }
                if count > 0 {
                    div { class: "pa",
                        Button { onclick: move |_| ask.call(ProposalBulkAction::Approve), "{decide_words(ProposalBulkAction::Approve, count)}" }
                        Button { kind: ButtonKind::Quiet, onclick: move |_| ask.call(ProposalBulkAction::Reject), "{decide_words(ProposalBulkAction::Reject, count)}" }
                    }
                }
            }
        }
    }
}
