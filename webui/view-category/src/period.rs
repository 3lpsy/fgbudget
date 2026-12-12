//! Which transactions the page lists: a period ending with the month shown, and the filters.
use fgbudget_webui_component_transactions::Period;
use fgbudget_webui_model::{Month, TransactionQuery};

/// What the list and its total ask for. An empty id is a filter left open.
pub(crate) fn query(
    category_id: &str,
    period: Period,
    month: Month,
    payee_id: &str,
    account_id: &str,
) -> TransactionQuery {
    let chosen = |id: &str| (!id.is_empty()).then(|| id.to_owned());
    let (from, to) = period.range(month);
    TransactionQuery {
        account_id: chosen(account_id),
        category_id: Some(category_id.to_owned()),
        payee_id: chosen(payee_id),
        from,
        to,
        ..TransactionQuery::default()
    }
}
