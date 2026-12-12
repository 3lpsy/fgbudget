use std::collections::{BTreeSet, HashMap};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use fgbudget_activity_log::{Actor as LogActor, Entry, codes, record};
use fgbudget_auth::{Actor, Via};
use fgbudget_extractors::BudgetScope;
use fgbudget_orm::DbConnection;
use fgbudget_proposals::{Draft, Origin, Proposal, ProposalError};
use fgbudget_queries::find_users;
use fgbudget_wire::ProposalActionData;
use fgbudget_wire_meta::ApiError;
use serde_json::json;

use crate::AppState;
use crate::session::shown_name;

/// Who a proposal comes from: as stored, and as the activity log names them.
pub struct Proposer {
    pub origin: Origin,
    pub origin_ref: Option<String>,
    pub user_id: Option<String>,
    pub actor: LogActor,
}

/// How received mail and reference jobs file proposals. A preview reads every area, so
/// `fgbudget-handlers-proposals`, above them all, implements it and the server hands it over.
#[async_trait]
pub trait ProposalFiling: Send + Sync {
    /// The draft to store and how many rows it changes, previewed against the budget as it
    /// is. Nothing is stored.
    async fn prepare(
        &self,
        state: &AppState,
        scope: &BudgetScope,
        action: &ProposalActionData,
        proposer: &Proposer,
        note: String,
    ) -> Result<(Draft, u32), ApiError>;

    /// Previews, stores and logs one proposal. The caller checked proposals are on.
    async fn file(
        &self,
        state: &AppState,
        scope: &BudgetScope,
        action: &ProposalActionData,
        proposer: Proposer,
        note: String,
    ) -> Result<Proposal, ApiError>;
}

pub async fn log_created(
    state: &AppState,
    stored: &Proposal,
    actor: LogActor,
    affected: u32,
    now: DateTime<Utc>,
) {
    let detail = json!({ "kind": stored.kind, "affected": affected });
    let entry = Entry::new(&stored.file_id, actor, codes::PROPOSAL_CREATED, &stored.id);
    let entry = entry.by(stored.user_id.as_deref()).with_detail(detail);
    record(&state.db, entry, now).await;
    tracing::info!(
        budget_id = %stored.file_id,
        proposal_id = %stored.id,
        proposal_kind = %stored.kind,
        origin = stored.origin.as_str(),
        affected = affected,
        "proposal created"
    );
}

pub fn proposal_error(error: ProposalError) -> ApiError {
    match error {
        ProposalError::TooMany(most) => ApiError::conflict(format!(
            "This budget already has {most} proposals waiting; decide some first"
        )),
        ProposalError::Query(error) => error.into(),
    }
}

/// The activity log's name for whoever made a request.
pub fn actor_of(actor: &Actor) -> LogActor {
    match actor.via {
        Via::Session { .. } => LogActor::Person,
        Via::ApiKey { .. } => LogActor::ApiKey,
        Via::McpGrant { .. } | Via::OAuth { .. } => LogActor::Mcp,
    }
}

/// The names of these users by id, read once for a whole answer. Member or not: an admin
/// acts on budgets that are not theirs and is named all the same.
pub async fn names<'a>(
    db: &DbConnection,
    ids: impl IntoIterator<Item = &'a str>,
) -> Result<HashMap<String, String>, ApiError> {
    let ids: BTreeSet<&str> = ids.into_iter().collect();
    let ids: Vec<&str> = ids.into_iter().collect();
    let named = find_users(db, &ids).await?.into_iter().map(|user| {
        let name = shown_name(user.display_name.as_deref(), &user.user_name);
        (user.id, name)
    });
    Ok(named.collect())
}
