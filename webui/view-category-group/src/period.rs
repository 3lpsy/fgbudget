//! Which transactions the page lists: the group's, in a period ending with the month shown.
use fgbudget_webui_component_transactions::Period;
use fgbudget_webui_model::{Month, TransactionQuery};

/// What the list, its total and a selection of all of it ask for.
pub(crate) fn query(group_id: &str, period: Period, month: Month) -> TransactionQuery {
    let (from, to) = period.range(month);
    TransactionQuery {
        category_group_id: Some(group_id.to_owned()),
        from,
        to,
        ..TransactionQuery::default()
    }
}
