use fgbudget_actual_queries::{Date, RegisterOrder, TransactionFilter, register_page};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_mail::mark_mail;
use fgbudget_orm::DbConnection;
use fgbudget_wire::{SortDirection, TransactionPageData, TransactionQuery, TransactionSort};
use fgbudget_wire_meta::{ApiError, PageLimits, ResponseData};

use super::data::transaction_data;
use super::search_amount::budget_search_amount;
use crate::merges::mark;

pub fn date(text: Option<&str>) -> Result<Option<Date>, ApiError> {
    let parsed = text.map(str::parse::<Date>).transpose();
    parsed.map_err(|_| ApiError::invalid("A date is written YYYY-MM-DD"))
}

/// What a query narrows the list to, its paging aside.
pub(crate) fn filter_of(
    query: &TransactionQuery,
    search_amount: Option<i64>,
) -> Result<TransactionFilter, ApiError> {
    let search = Some(query.search.trim()).filter(|text| !text.is_empty());
    Ok(TransactionFilter {
        account: query.account_id.clone(),
        from: date(query.from.as_deref())?,
        to: date(query.to.as_deref())?,
        category: query.category_id.clone(),
        category_group: query.category_group_id.clone(),
        payee: query.payee_id.clone(),
        search: search.map(str::to_owned),
        search_amount,
        cleared: query.uncleared.then_some(false),
        uncategorized: query.uncategorized,
        ..TransactionFilter::default()
    })
}

/// One page of the budget's transactions, in register order, each split whole.
pub async fn handle(
    db: &DbConnection,
    budget: &mut ReadBudget<'_>,
    pages: &PageLimits,
    query: TransactionQuery,
) -> Result<ResponseData<TransactionPageData>, ApiError> {
    let order = match (
        query.sort.unwrap_or_default(),
        query.direction.unwrap_or_default(),
    ) {
        (TransactionSort::Date, SortDirection::Desc) => RegisterOrder::DateDesc,
        (TransactionSort::Date, SortDirection::Asc) => RegisterOrder::DateAsc,
        (TransactionSort::Amount, SortDirection::Desc) => RegisterOrder::AmountDesc,
        (TransactionSort::Amount, SortDirection::Asc) => RegisterOrder::AmountAsc,
        (TransactionSort::CategorizedAt, SortDirection::Desc) => RegisterOrder::CategorizedDesc,
        (TransactionSort::CategorizedAt, SortDirection::Asc) => RegisterOrder::CategorizedAsc,
    };
    let limit = pages.size(query.size)?;
    let amount = budget_search_amount(budget, &query.search).await?;
    let filter = filter_of(&query, amount)?;
    let file_id = budget.file().id.clone();
    let live = budget.db().await?;
    let found = register_page(live, &filter, order, limit, query.after.as_deref()).await;
    let found = found.map_err(read_error)?;
    let lookup = Lookup::load(live).await?;
    let halves: Vec<Option<String>> = found
        .transactions
        .iter()
        .map(|row| row.transfer_id.clone())
        .collect();
    let rows = found.transactions.into_iter();
    let mut items: Vec<_> = rows.map(|row| transaction_data(row, &lookup)).collect();
    mark(db, &file_id, &lookup, &mut items, &halves).await?;
    mark_mail(db, &file_id, &mut items).await?;
    Ok(ResponseData::from_data(TransactionPageData {
        items,
        next: found.next,
    }))
}

pub async fn get(
    db: &DbConnection,
    budget: &mut ReadBudget<'_>,
    id: &str,
) -> Result<ResponseData<fgbudget_wire::TransactionData>, ApiError> {
    Ok(ResponseData::from_data(
        super::marked(db, budget, id).await?,
    ))
}
