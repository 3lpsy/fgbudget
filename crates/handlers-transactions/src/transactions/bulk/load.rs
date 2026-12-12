use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::TransactionBulkData;
use fgbudget_wire_meta::ApiError;

use super::target::{Target, targets};
use crate::transactions::search_amount::budget_search_amount;

/// What a bulk request acts on: the budget's names and each transaction it names, read
/// once whatever their number.
pub struct Loaded {
    pub lookup: Lookup,
    pub targets: Vec<Target>,
}

pub(crate) async fn load(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    data: &TransactionBulkData,
) -> Result<Loaded, ApiError> {
    let search = data
        .filter
        .as_ref()
        .map_or("", |query| query.search.as_str());
    let amount = budget_search_amount(budget, search).await?;
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    let targets = targets(live, data, amount, state.bulk_max_items).await?;
    Ok(Loaded { lookup, targets })
}
