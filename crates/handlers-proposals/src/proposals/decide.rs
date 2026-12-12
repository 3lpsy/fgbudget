use chrono::Utc;
use fgbudget_activity_log::{Entry, codes, record};
use fgbudget_auth::Actor;
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::{actor_of, proposal_error};
use fgbudget_proposals::{Proposal, State};
use fgbudget_trace_context::in_current_context;
use fgbudget_wire::{ProposalActionData, ProposalUndoData};
use fgbudget_wire_meta::ApiError;
use serde_json::json;

use super::apply::{accept_inbox, apply};
use super::data::{json as text, refusal_words};
use super::preview::{Preview, preview, preview_open};

/// Under what the store takes for an undo.
const MAX_STORED_UNDO_BYTES: usize = 500_000;
const UNREADABLE: &str = "This proposal was written by a newer server and cannot be applied";
const BROKEN: &str = "The server failed while applying this. Check the budget before trying again.";

/// How one approval ended.
pub(crate) enum Approval {
    /// The change is made; this takes it back, where something does.
    Applied(Option<ProposalUndoData>),
    /// The budget moved since the preview: nothing was changed, the preview was replaced
    /// and the proposal waits again.
    Stale,
    /// It can no longer be made; the proposal says why.
    Failed(String),
    /// Already decided, or expired.
    NotPending,
    NotFound,
}

// What one attempt did, before the proposal is told.
enum Attempt {
    Unpreviewable(ApiError),
    Moved(Preview),
    Refused(ApiError),
    Done(Option<ProposalUndoData>),
}

// Previews again and applies only when the person saw exactly this. Every kind but the
// inbox's does both in one hold of the budget, so nothing can move in between.
async fn attempt(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    proposal: &Proposal,
    action: ProposalActionData,
) -> Attempt {
    if let ProposalActionData::BudgetChange { change } = &action
        && !crate::budget_changes::is_ledger(change)
    {
        return match preview(state, scope, &action).await {
            Err(error) => Attempt::Unpreviewable(error),
            Ok(now) if now.basis != proposal.basis => Attempt::Moved(now),
            Ok(_) => match crate::budget_changes::apply_scoped(state, actor, scope, change.clone())
                .await
            {
                Ok(_) => Attempt::Done(None),
                Err(error) => Attempt::Refused(error),
            },
        };
    }
    if let ProposalActionData::AcceptInbox { item_ids } = &action {
        return match preview(state, scope, &action).await {
            Err(error) => Attempt::Unpreviewable(error),
            Ok(now) if now.basis != proposal.basis => Attempt::Moved(now),
            Ok(_) => match accept_inbox(state, scope, item_ids.clone()).await {
                Ok(undo) => Attempt::Done(undo),
                Err(error) => Attempt::Refused(error),
            },
        };
    }
    let mut budget = match scope.open().await {
        Ok(budget) => budget,
        Err(error) => return Attempt::Unpreviewable(error),
    };
    match preview_open(state, &mut budget, &action).await {
        Err(error) => Attempt::Unpreviewable(error),
        Ok((now, _)) if now.basis != proposal.basis => Attempt::Moved(now),
        // The rows the preview read are the ones written: nothing moved under this hold.
        Ok((_, held)) => match apply(state, &mut budget, actor, (action, held)).await {
            Ok(undo) => Attempt::Done(undo),
            Err(error) => Attempt::Refused(error),
        },
    }
}

/// A proposal's `revised_at` as the API shows it, `0` when it has none.
fn revision_of(proposal: &Proposal) -> i64 {
    proposal.revised_at.map_or(0, |at| at.timestamp())
}

async fn log(state: &AppState, actor: &Actor, proposal: &Proposal, code: &'static str) {
    let detail = json!({ "kind": proposal.kind });
    let entry = Entry::new(&proposal.file_id, actor_of(actor), code, &proposal.id);
    let entry = entry.by(Some(&actor.user_id)).with_detail(detail);
    record(&state.db, entry, Utc::now()).await;
    tracing::info!(
        budget_id = %proposal.file_id,
        proposal_id = %proposal.id,
        proposal_kind = %proposal.kind,
        code,
        "proposal decided"
    );
}

async fn fail(
    state: &AppState,
    actor: &Actor,
    proposal: &Proposal,
    reason: String,
) -> Result<Approval, ApiError> {
    let failed = state
        .proposals
        .failed(&proposal.file_id, &proposal.id, &reason);
    failed.await.map_err(proposal_error)?;
    log(state, actor, proposal, codes::PROPOSAL_FAILED).await;
    Ok(Approval::Failed(reason))
}

/// Approves one proposal in a task of its own: a request cut off by its deadline, or by a
/// client that hangs up, stops waiting, and the claim the approval took is still settled.
/// `shown` is the revision the person saw; a proposal revised since is stale.
pub(crate) async fn approve(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    shown: Option<i64>,
) -> Result<Approval, ApiError> {
    let (state, actor, scope, id) = (state.clone(), actor.clone(), scope.clone(), id.to_owned());
    let work = async move { claim_and_apply(&state, &actor, &scope, &id, shown).await };
    let task = tokio::spawn(in_current_context(work));
    task.await
        .map_err(|_| ApiError::panic("Internal server error"))?
}

/// Claims one proposal, so no other approval can, and settles the claim whatever happens.
/// A server error while previewing gives the claim back unchanged.
async fn claim_and_apply(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    id: &str,
    shown: Option<i64>,
) -> Result<Approval, ApiError> {
    let file_id = scope.file().id.as_str();
    let proposals = &state.proposals;
    let found = proposals.find(file_id, id).await.map_err(proposal_error)?;
    let Some(found) = found else {
        return Ok(Approval::NotFound);
    };
    // A preview revised since the person saw it is applied only once they have seen it.
    let is_unseen = |proposal: &Proposal| shown.is_some_and(|at| at != revision_of(proposal));
    if is_unseen(&found) {
        let is_pending = found.state == State::Pending.as_str();
        return Ok(if is_pending {
            Approval::Stale
        } else {
            Approval::NotPending
        });
    }
    let claimed = proposals
        .claim(file_id, id, &actor.user_id, Utc::now())
        .await;
    let Some(proposal) = claimed.map_err(proposal_error)? else {
        return Ok(Approval::NotPending);
    };
    // Revised between that look and the claim: given back to wait, to be seen again.
    if is_unseen(&proposal) {
        let same = (proposal.preview.as_str(), proposal.basis.as_str());
        let back = proposals.revised(file_id, id, same, Utc::now()).await;
        back.map_err(proposal_error)?;
        return Ok(Approval::Stale);
    }
    let Ok(action) = serde_json::from_str::<ProposalActionData>(&proposal.action) else {
        return fail(state, actor, &proposal, UNREADABLE.to_owned()).await;
    };
    match attempt(state, actor, scope, &proposal, action).await {
        Attempt::Unpreviewable(error) if error.status() >= 500 => {
            let same = (proposal.preview.as_str(), proposal.basis.as_str());
            let back = proposals.revised(file_id, id, same, Utc::now()).await;
            back.map_err(proposal_error)?;
            Err(error)
        }
        Attempt::Unpreviewable(error) => fail(state, actor, &proposal, refusal_words(&error)).await,
        Attempt::Moved(now) => {
            let new = (text(&now.data)?, now.basis);
            let revised = proposals.revised(file_id, id, (&new.0, &new.1), Utc::now());
            revised.await.map_err(proposal_error)?;
            Ok(Approval::Stale)
        }
        Attempt::Refused(error) if error.status() >= 500 => {
            fail(state, actor, &proposal, BROKEN.to_owned()).await
        }
        Attempt::Refused(error) => fail(state, actor, &proposal, refusal_words(&error)).await,
        Attempt::Done(undo) => {
            // An undo too large to keep is still answered to the one who approved.
            let stored = undo.as_ref().map(text).transpose()?;
            let stored = stored.filter(|undo| undo.len() <= MAX_STORED_UNDO_BYTES);
            let applied = proposals.applied(file_id, id, stored.as_deref()).await;
            applied.map_err(proposal_error)?;
            log(state, actor, &proposal, codes::PROPOSAL_APPLIED).await;
            Ok(Approval::Applied(undo))
        }
    }
}

/// Rejects one proposal. False when it was not pending.
pub(crate) async fn reject(
    state: &AppState,
    actor: &Actor,
    proposal: &Proposal,
) -> Result<bool, ApiError> {
    let key = (proposal.file_id.as_str(), proposal.id.as_str());
    let rejected = state
        .proposals
        .reject(key.0, key.1, &actor.user_id, Utc::now());
    let is_rejected = rejected.await.map_err(proposal_error)?;
    if is_rejected {
        log(state, actor, proposal, codes::PROPOSAL_REJECTED).await;
    }
    Ok(is_rejected)
}
