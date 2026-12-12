use chrono::Utc;
use fgbudget_activity_log::Actor as LogActor;
use fgbudget_auth::{Actor, Via};
use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers::filing::{Proposer, actor_of, log_created, names, proposal_error};
use fgbudget_proposals::{Draft, Origin, Proposal};
use fgbudget_wire::{ProposalActionData, ProposalData, ProposalStoreData};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{ensure_enabled, json as text, people, proposal_data};
use super::preview::preview;

/// Stores a change for a person to approve. The action is checked and previewed against the
/// budget as it is, exactly as the write it stands for would be; the budget is not touched.
pub async fn handle(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: ProposalStoreData,
) -> Result<ResponseData<ProposalData>, ApiError> {
    ensure_enabled(state)?;
    ensure_may_request(actor, scope, &data.action)?;
    let (origin, origin_ref) = match &actor.via {
        Via::McpGrant { grant_id, .. } => (Origin::Mcp, Some(format!("grant:{grant_id}"))),
        Via::OAuth { .. } => (Origin::Mcp, Some(format!("oauth:{}", actor.user_id))),
        Via::Session { .. } => (Origin::Person, None),
        Via::ApiKey { id, .. } => (Origin::ApiKey, Some(id.to_string())),
    };
    let proposer = Proposer {
        origin,
        origin_ref,
        user_id: Some(actor.user_id.clone()),
        actor: actor_of(actor),
    };
    stored(state, scope, data, proposer).await
}

/// Stores a change a tool asked for on the actor's behalf, as `handle` stores a person's: the
/// proposal and the activity log name `origin` (an MCP client, the assistant) and `origin_ref`.
pub async fn handle_from(
    state: &AppState,
    actor: &Actor,
    scope: &BudgetScope,
    data: ProposalStoreData,
    origin: Origin,
    origin_ref: Option<String>,
) -> Result<ResponseData<ProposalData>, ApiError> {
    ensure_enabled(state)?;
    ensure_may_request(actor, scope, &data.action)?;
    let proposer = Proposer {
        origin,
        origin_ref,
        user_id: Some(actor.user_id.clone()),
        actor: logged_as(origin),
    };
    stored(state, scope, data, proposer).await
}

async fn stored(
    state: &AppState,
    scope: &BudgetScope,
    data: ProposalStoreData,
    proposer: Proposer,
) -> Result<ResponseData<ProposalData>, ApiError> {
    let stored = file(state, scope, &data.action, proposer, data.note).await?;
    let names = names(&state.db, people(&stored)).await?;
    Ok(ResponseData::from_data(proposal_data(stored, &names)?))
}

/// The activity log's name for a proposal's origin, which a tool's call is logged as too.
pub fn logged_as(origin: Origin) -> LogActor {
    match origin {
        Origin::Person => LogActor::Person,
        Origin::ApiKey => LogActor::ApiKey,
        Origin::Assistant => LogActor::Assistant,
        Origin::Mcp => LogActor::Mcp,
        Origin::Mail => LogActor::Mail,
        Origin::Reference => LogActor::Reference,
    }
}

/// Previews and stores one proposal, and logs it. The caller checked proposals are on.
pub(crate) async fn file(
    state: &AppState,
    scope: &BudgetScope,
    action: &ProposalActionData,
    proposer: Proposer,
    note: String,
) -> Result<Proposal, ApiError> {
    let (draft, affected) = prepare(state, scope, action, &proposer, note).await?;
    let now = Utc::now();
    let stored = state
        .proposals
        .create(draft, now)
        .await
        .map_err(proposal_error)?;
    log_created(state, &stored, proposer.actor, affected, now).await;
    Ok(stored)
}

/// Preview outside the server database write transaction that stores the proposal.
pub(crate) async fn prepare(
    state: &AppState,
    scope: &BudgetScope,
    action: &ProposalActionData,
    proposer: &Proposer,
    note: String,
) -> Result<(Draft, u32), ApiError> {
    let file = scope.file();
    let previewed = preview(state, scope, action).await?;
    let draft = Draft {
        file_id: file.id.clone(),
        origin: proposer.origin,
        origin_ref: proposer.origin_ref.clone(),
        user_id: proposer.user_id.clone(),
        kind: action.kind().to_owned(),
        action: text(action)?,
        preview: text(&previewed.data)?,
        basis: previewed.basis,
        note,
    };
    Ok((draft, previewed.data.affected))
}

fn ensure_may_request(
    actor: &Actor,
    scope: &BudgetScope,
    action: &ProposalActionData,
) -> Result<(), ApiError> {
    use fgbudget_wire::BudgetChangeData as C;
    if let ProposalActionData::BudgetChange {
        change: C::LinkBankAccount { .. } | C::UnlinkBankAccount { .. } | C::DisconnectBank { .. },
    } = action
    {
        fgbudget_handlers::bank::ensure_manager(actor, scope.file())?;
    }
    Ok(())
}
