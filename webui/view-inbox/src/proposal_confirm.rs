use std::collections::BTreeMap;

use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, Sheet};
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_model::{
    Id, Proposal, ProposalBulkAction, ProposalBulkDone, ProposalBulkInput, ProposalSkipReason,
};
use fgbudget_webui_provider_backend::{use_api, use_write};

use fgbudget_webui_component_inbox::proposal_undo_toast;

use crate::proposal_desk::{Desk, failed_of};
use crate::proposal_words::{changes_words, decide_words, decided_words};
use crate::ticks::{TickList, TickRow};

/// One decision about to be made for several proposals, waiting for a yes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Deciding {
    pub proposals: Vec<Proposal>,
    pub action: ProposalBulkAction,
}

/// A proposal as the sheet lists it: what it would change, how much, and who proposed it.
pub(crate) fn tick_row(proposal: &Proposal) -> TickRow {
    TickRow {
        id: proposal.id.clone(),
        title: proposal.preview.summary.clone(),
        figure: changes_words(proposal.preview.affected),
        detail: proposal.proposer(),
    }
}

/// Before one decision goes to several proposals: each with a tick so some can be left out
/// and the count on the button. The toast that follows says how many were skipped and why,
/// and undoes what an approval applied; each that failed keeps its card, with the reason.
#[component]
pub(crate) fn DecideSheet(
    deciding: Deciding,
    selection: Selection,
    desk: Desk,
    onclose: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let left_out = use_signal(Vec::<Id>::new);
    let action = deciding.action;
    let ticked: Vec<Id> = deciding
        .proposals
        .iter()
        .map(|proposal| proposal.id.clone())
        .filter(|id| !left_out().contains(id))
        .collect();
    let count = ticked.len();
    let done = use_callback(move |()| {
        // The decided cards are no longer selected.
        if selection.is_picking() {
            selection.pick_all(Vec::new());
        }
        onclose.call(());
    });
    // The revision of each preview the sheet lists, so one revised since is skipped as stale.
    let shown: BTreeMap<Id, i64> = deciding
        .proposals
        .iter()
        .filter_map(|proposal| Some((proposal.id.clone(), proposal.revised_at?)))
        .collect();
    let send = use_callback(move |()| {
        let backend = api.backend();
        let input = ProposalBulkInput {
            ids: ticked.clone(),
            action,
            revised_at: Some(shown.clone()),
        };
        write.submit(
            async move {
                let all = backend.decide_proposals(input).await?;
                let failed = failed_of(&*backend, &all.skipped).await;
                Ok((all, failed))
            },
            move |(all, failed): &(ProposalBulkDone, Vec<Proposal>)| {
                api.know_proposals(all.pending);
                let stale = all
                    .skipped
                    .iter()
                    .filter(|row| row.reason == ProposalSkipReason::Stale);
                desk.moved(stale.map(|row| row.id.clone()).collect());
                desk.failed(failed.clone());
                let words = decided_words(action, all.applied, &all.skipped);
                proposal_undo_toast(api, words, all.undo.clone());
                String::new()
            },
            done,
        );
    });
    let rows: Vec<TickRow> = deciding.proposals.iter().map(tick_row).collect();
    rsx! {
        Sheet { title: "{decide_words(action, deciding.proposals.len())}?", onclose,
            TickList { rows, left_out }
            if !write.problem().is_empty() {
                p { class: "hint warn", role: "alert", id: "confirm-refused", "Not done. {write.problem()}" }
            }
            div { class: "foot",
                Button { is_disabled: count == 0, is_busy: write.is_busy(), onclick: move |_| send.call(()), "{decide_words(action, count)}" }
            }
        }
    }
}
