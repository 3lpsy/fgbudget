use fgbudget_actual_queries::{category_top_payees, uncategorized_top_payees};
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::accounts::count;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers_transactions::transactions::list::date;
use fgbudget_pseudo_category::PseudoCategory;
use fgbudget_wire::{TopPayeeData, TopPayeesQuery};
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::ensure_category;

/// How many payees the page ranks.
const SHOWN: u32 = 10;

/// The payees most of a category's money went to or came from in a period, largest first.
/// The Uncategorized pseudo category answers by its reserved id, for its spending.
pub async fn handle(
    budget: &mut ReadBudget<'_>,
    id: &str,
    query: TopPayeesQuery,
) -> Result<ResponseData<Vec<TopPayeeData>>, ApiError> {
    let (from, to) = (date(query.from.as_deref())?, date(query.to.as_deref())?);
    let live = budget.db().await?;
    let found = if PseudoCategory::from_id(id).is_some() {
        uncategorized_top_payees(live, from, to, SHOWN).await
    } else {
        ensure_category(live, id).await?;
        category_top_payees(live, id, from, to, SHOWN).await
    };
    let payees = found.map_err(read_error)?.into_iter();
    let payees = payees.map(|payee| TopPayeeData {
        payee_id: payee.payee,
        payee_name: payee.name,
        count: count(payee.count),
        amount: payee.amount,
    });
    Ok(ResponseData::from_data(payees.collect()))
}
