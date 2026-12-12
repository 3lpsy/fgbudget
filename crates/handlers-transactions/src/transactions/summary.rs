use fgbudget_actual_queries::{TransactionFilter, transaction_summary};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_wire::{TransactionSummaryData, TransactionSummaryQuery};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::list::date;
use super::search_amount::budget_search_amount;

/// How many transactions the list shows for these filters over all its pages, and what
/// their rows add up to. The filters read as the list reads them.
pub async fn handle(
    budget: &mut ReadBudget<'_>,
    query: TransactionSummaryQuery,
) -> Result<ResponseData<TransactionSummaryData>, ApiError> {
    let search = Some(query.search.trim()).filter(|text| !text.is_empty());
    let search_amount = budget_search_amount(budget, &query.search).await?;
    let filter = TransactionFilter {
        account: query.account_id,
        from: date(query.from.as_deref())?,
        to: date(query.to.as_deref())?,
        category: query.category_id,
        category_group: query.category_group_id,
        payee: query.payee_id,
        search: search.map(str::to_owned),
        search_amount,
        cleared: query.uncleared.then_some(false),
        uncategorized: query.uncategorized,
        ..TransactionFilter::default()
    };
    let found = transaction_summary(budget.db().await?, &filter).await;
    let found = found.map_err(read_error)?;
    Ok(ResponseData::from_data(TransactionSummaryData {
        count: u64::try_from(found.count).unwrap_or_default(),
        amount: found.amount,
    }))
}
