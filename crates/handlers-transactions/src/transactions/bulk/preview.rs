use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_wire::{BulkActionData, BulkSkipReason, TransactionBulkData};
use fgbudget_wire_meta::ApiError;

use super::handle::ensure_shown;
use super::load::{Loaded, load};
use super::plan::set_category;

/// The rows a `set_category` names, read with nothing written and its category checked as
/// the bulk action checks it. `handle::write` takes them to make the change itself.
pub async fn category_targets(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    data: &TransactionBulkData,
) -> Result<Loaded, ApiError> {
    let BulkActionData::SetCategory { category_id } = &data.action else {
        return Err(ApiError::invalid("Only a category can be previewed"));
    };
    ensure_shown(budget.db().await?, category_id.as_deref()).await?;
    load(state, budget, data).await
}

/// Why a `set_category` would leave each loaded row alone, in the rows' order: the skips
/// are the bulk action's own.
pub fn category_skips(loaded: &Loaded, category_id: Option<&str>) -> Vec<Option<BulkSkipReason>> {
    let edit_of = set_category(category_id);
    let verdicts = loaded.targets.iter().map(|target| {
        let verdict = target.open_row(&loaded.lookup).and_then(&edit_of);
        verdict.err()
    });
    verdicts.collect()
}

pub async fn selection(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    request: &TransactionBulkData,
) -> Result<(Loaded, Vec<fgbudget_wire::BulkSkipData>), ApiError> {
    let selected = load(state, budget, request).await?;
    let db = budget.db().await?;
    if let BulkActionData::SetCategory { category_id } = &request.action {
        ensure_shown(db, category_id.as_deref()).await?;
    }
    let (planned, _) = super::handle::plan_action(db, &selected, &request.action).await?;
    Ok((selected, planned.skipped))
}
