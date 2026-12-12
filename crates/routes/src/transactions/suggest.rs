use axum::Json;
use axum::extract::State;
use fgbudget_extractors::{Actor, Body, BudgetScope, EntityId};
use fgbudget_handlers::AppState;
use fgbudget_handlers_transactions::transactions;
use fgbudget_handlers_transactions::transactions::suggest::SuggestRefusal;
use fgbudget_wire::{SuggestedData, SuggestionDraftData, SuggestionsData, SuggestionsResultData};

/// What a suggestion route answers: a refusal may carry `Retry-After`.
type Suggested<T> = Result<Json<fgbudget_wire_meta::ResponseData<T>>, SuggestRefusal>;

/// POST /transactions/{id}/suggestion
pub(super) async fn suggest(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    EntityId(id): EntityId,
) -> Suggested<SuggestedData> {
    let bridge = state.bridge.as_ref();
    let asked = transactions::suggest::one::handle(bridge, &actor, scope.file(), &id);
    Ok(Json(asked.await?))
}

/// POST /transactions/suggestion
pub(super) async fn suggest_draft(
    State(state): State<AppState>,
    scope: BudgetScope,
    Body(data): Body<SuggestionDraftData>,
) -> Suggested<SuggestedData> {
    let asked = transactions::suggest::draft::handle(state.bridge.as_ref(), &scope, data);
    Ok(Json(asked.await?))
}

/// POST /transactions/suggestions
pub(super) async fn suggest_many(
    State(state): State<AppState>,
    actor: Actor,
    scope: BudgetScope,
    Body(data): Body<SuggestionsData>,
) -> Suggested<SuggestionsResultData> {
    let bridge = state.bridge.as_ref();
    let asked = transactions::suggest::many::handle(bridge, &actor, scope.file(), data);
    Ok(Json(asked.await?))
}
