use std::sync::Arc;

use fgbudget_actual_math::Month;
use fgbudget_actual_queries::{UncategorizedMonth, uncategorized_month_sums};
use fgbudget_extractors::ReadBudget;
use fgbudget_orm::DbConnection;
use fgbudget_pseudo_category::PseudoCategory;
use fgbudget_wire::UncategorizedData;
use fgbudget_wire_meta::ApiError;

use crate::errors::read_error;

/// The Uncategorized pseudo category of `first` through `last`, a month without any left
/// out. Remembered like the figures it is shown beside.
pub async fn uncategorized_from(
    budget: &mut ReadBudget<'_>,
    first: Month,
    last: Month,
) -> Result<Arc<Vec<UncategorizedMonth>>, ApiError> {
    let key = format!("uncategorized:{first}:{last}");
    let compute = async |live: &DbConnection| {
        let sums = uncategorized_month_sums(live, first, last).await;
        sums.map_err(read_error)
    };
    budget.remembered(key, compute).await
}

/// What `month` spent without a category: zero or negative.
pub fn uncategorized_spent(sums: &[UncategorizedMonth], month: Month) -> i64 {
    let found = sums.iter().find(|sum| sum.month == month);
    found.map_or(0, |sum| sum.spent)
}

/// The pseudo category's row for `shown`, compared with the `earlier` months as a stored
/// category's row is: last month, and the mean of at most `average_months` of them.
pub(crate) fn uncategorized_data(
    sums: &[UncategorizedMonth],
    shown: Month,
    earlier: &[Month],
    average_months: u32,
) -> UncategorizedData {
    let pseudo = PseudoCategory::Uncategorized;
    let month = sums.iter().find(|sum| sum.month == shown);
    let count = |count: i64| u32::try_from(count).unwrap_or(u32::MAX);
    let most = usize::try_from(average_months).unwrap_or(usize::MAX);
    let recent: Vec<i64> = earlier
        .iter()
        .rev()
        .take(most)
        .map(|month| uncategorized_spent(sums, *month))
        .collect();
    let total = recent.iter().copied().fold(0_i64, i64::saturating_add);
    UncategorizedData {
        id: pseudo.id().to_owned(),
        name: pseudo.name().to_owned(),
        pseudo: true,
        spent: month.map_or(0, |sum| sum.spent),
        count: month.map_or(0, |sum| count(sum.spent_count)),
        received: month.map_or(0, |sum| sum.received),
        received_count: month.map_or(0, |sum| count(sum.received_count)),
        previous_spent: recent.first().copied().unwrap_or_default(),
        average_spent: total / i64::try_from(recent.len().max(1)).unwrap_or(1),
    }
}
