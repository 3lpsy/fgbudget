use std::sync::Arc;

use fgbudget_actual_queries::{payee_last_used, payees};
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_text_fold::fold;
use fgbudget_wire::PayeeData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use fgbudget_handlers::accounts::count;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_rules::{payee_categories, stored_rules};

/// The payees a person can pick, by name. Transfer payees stand for accounts and are left
/// out: a transfer names its account.
pub async fn handle(budget: &mut ReadBudget<'_>) -> Result<ResponseData<Vec<PayeeData>>, ApiError> {
    // The counts and last uses read every transaction: kept until the budget changes.
    let listed = budget.remembered("payees".to_owned(), listed).await?;
    Ok(ResponseData::from_data(Arc::unwrap_or_clone(listed)))
}

async fn listed(live: &DbConnection) -> Result<Vec<PayeeData>, ApiError> {
    let found = payees(live).await.map_err(read_error)?;
    let last_used = payee_last_used(live).await.map_err(read_error)?;
    let rule_categories = payee_categories(&stored_rules(live).await?);
    let lookup = Lookup::load(live).await?;
    let people = found
        .into_iter()
        .filter(|payee| payee.transfer_account.is_none());
    let mut listed: Vec<PayeeData> = people
        .map(|payee| PayeeData {
            transaction_count: count(payee.usage),
            last_used: last_used.get(&payee.id).map(|date| date.to_string()),
            rule_category_name: rule_categories
                .get(&payee.id)
                .and_then(|category| lookup.category_name(category)),
            id: payee.id,
            name: payee.name,
        })
        .collect();
    // The paged list's order: folded as search folds, so "École" sorts among the e's.
    listed.sort_by_cached_key(|payee| (fold(&payee.name).into_owned(), payee.id.clone()));
    Ok(listed)
}
