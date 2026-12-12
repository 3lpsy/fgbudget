use fgbudget_extractors::BudgetScope;
use fgbudget_handlers::AppState;
use fgbudget_handlers_proposals::proposals::post;
use fgbudget_wire::{ProposalActionData, ProposalStoreData};
use fgbudget_wire_meta::ApiError;
use serde_json::{Value as Json, json};
use validator::Validate;

use crate::Caller;

/// What a propose tool filed: the stored proposal as the API answers it, and its id.
pub(crate) struct Filed {
    pub answer: Json,
    pub proposal_id: String,
}

/// The body `POST /proposals` would take for these arguments: the action's fields with its
/// `type`, and the note. Validated as that route validates it.
pub(crate) fn store_data(kind: &str, arguments: Json) -> Result<ProposalStoreData, ApiError> {
    let Json::Object(mut fields) = arguments else {
        return Err(ApiError::parsing("The arguments do not fit the tool"));
    };
    fields.remove("budget");
    let note = match fields.remove("note") {
        Some(Json::String(note)) => note,
        _ => String::new(),
    };
    let action = if crate::changes::PROPOSALS
        .iter()
        .any(|tool| matches!(tool.job,crate::tool::Job::ProposeChange(name) if name == kind))
    {
        ProposalActionData::BudgetChange {
            change: crate::changes::command(kind, Json::Object(fields))?,
        }
    } else {
        fields.insert("type".to_owned(), json!(kind));
        serde_json::from_value(Json::Object(fields))
            .map_err(|_| ApiError::parsing("The arguments do not fit the tool"))?
    };
    let data = ProposalStoreData { action, note };
    data.validate()?;
    Ok(data)
}

/// Files the action of `kind` built from the arguments, exactly as `POST /proposals` would:
/// the same preview, bounds and record, with the caller's origin. Nothing is applied.
pub(crate) async fn run(
    state: &AppState,
    caller: &Caller,
    scope: &BudgetScope,
    kind: &'static str,
    arguments: Json,
) -> Result<Filed, ApiError> {
    let data = store_data(kind, arguments)?;
    let origin_ref = caller.origin_ref.clone();
    let stored =
        post::handle_from(state, &caller.actor, scope, data, caller.origin, origin_ref).await?;
    let proposal = stored
        .data
        .ok_or_else(|| ApiError::panic("Internal server error"))?;
    let proposal_id = proposal.id.clone();
    let answer =
        serde_json::to_value(proposal).map_err(|_| ApiError::panic("Internal server error"))?;
    Ok(Filed {
        answer,
        proposal_id,
    })
}
