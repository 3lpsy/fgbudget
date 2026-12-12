use std::collections::HashMap;

use fgbudget_auth::Actor;
use fgbudget_proposals::{Origin, Proposal, State};
use fgbudget_wire::{ProposalData, ProposalOrigin, ProposalPreviewData, ProposalState};
use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::AppState;

/// JSON of a wire type, to store or to digest. These always serialize; a failure is a bug.
pub(crate) fn json<T: serde::Serialize>(value: &T) -> Result<String, ApiError> {
    serde_json::to_string(value).map_err(|_| ApiError::panic("Internal server error"))
}

/// Refuses an action while proposals are off. Reads answer empty instead.
pub(crate) fn ensure_enabled(state: &AppState) -> Result<(), ApiError> {
    if state.proposals.settings().enabled {
        Ok(())
    } else {
        Err(ApiError::feature_disabled(
            "Proposals are off on this server",
        ))
    }
}

/// Approving and rejecting are a person's: an API key is refused unless the settings let
/// keys decide.
pub(crate) fn ensure_may_decide(state: &AppState, actor: &Actor) -> Result<(), ApiError> {
    if actor.is_session() || state.proposals.settings().api_keys_may_approve {
        Ok(())
    } else {
        Err(ApiError::unauthorized(
            "Sign in to approve or reject a proposal; an API key cannot",
        ))
    }
}

/// The first sentence a refusal carries: what a failed proposal says of itself.
pub(crate) fn refusal_words(error: &ApiError) -> String {
    let fields = error.0.field_errors();
    let mut messages = fields.values().flat_map(|errors| errors.iter());
    let found = messages.find_map(|error| error.message.as_ref().map(ToString::to_string));
    found.unwrap_or_else(|| "It could not be applied".to_owned())
}

/// Who a proposal names: the person who proposed it and the one who decided it.
pub(crate) fn people(proposal: &Proposal) -> impl Iterator<Item = &str> {
    [proposal.user_id.as_deref(), proposal.decided_by.as_deref()]
        .into_iter()
        .flatten()
}

fn state_data(state: &str) -> ProposalState {
    match State::parse(state) {
        Some(State::Pending) => ProposalState::Pending,
        Some(State::Approved) => ProposalState::Approved,
        Some(State::Applied) => ProposalState::Applied,
        Some(State::Rejected) => ProposalState::Rejected,
        Some(State::Expired) => ProposalState::Expired,
        // A state this server never wrote reads as ended.
        Some(State::Failed) | None => ProposalState::Failed,
    }
}

fn origin_data(origin: &str) -> ProposalOrigin {
    match Origin::parse(origin) {
        Some(Origin::Person) | None => ProposalOrigin::Person,
        Some(Origin::ApiKey) => ProposalOrigin::ApiKey,
        Some(Origin::Assistant) => ProposalOrigin::Assistant,
        Some(Origin::Mcp) => ProposalOrigin::Mcp,
        Some(Origin::Mail) => ProposalOrigin::Mail,
        Some(Origin::Reference) => ProposalOrigin::Reference,
    }
}

/// A stored proposal as the API shows it. One whose action this server can no longer read
/// is an error: it was written by a newer one.
pub(crate) fn proposal_data(
    proposal: Proposal,
    names: &HashMap<String, String>,
) -> Result<ProposalData, ApiError> {
    let unreadable = |_| {
        tracing::error!(proposal_id = %proposal.id, "a stored proposal could not be read");
        ApiError::panic("Internal server error")
    };
    let action = serde_json::from_str(&proposal.action).map_err(unreadable)?;
    let preview: ProposalPreviewData =
        serde_json::from_str(&proposal.preview).map_err(unreadable)?;
    let name_of = |id: &Option<String>| id.as_ref().and_then(|id| names.get(id).cloned());
    // A pending proposal past its time reads as expired before the upkeep says so.
    let is_past = proposal.expires_at <= chrono::Utc::now();
    let state = match state_data(&proposal.state) {
        ProposalState::Pending if is_past => ProposalState::Expired,
        state => state,
    };
    Ok(ProposalData {
        kind: proposal.kind,
        origin: origin_data(&proposal.origin),
        origin_ref: proposal.origin_ref,
        proposed_by: name_of(&proposal.user_id),
        note: proposal.note,
        action,
        preview,
        state,
        reason: proposal.reason,
        created_at: proposal.created_at.timestamp(),
        revised_at: proposal.revised_at.map(|at| at.timestamp()),
        expires_at: proposal.expires_at.timestamp(),
        decided_at: proposal.decided_at.map(|at| at.timestamp()),
        decided_by: name_of(&proposal.decided_by),
        undo: proposal
            .undo
            .and_then(|undo| serde_json::from_str(&undo).ok()),
        id: proposal.id,
    })
}
