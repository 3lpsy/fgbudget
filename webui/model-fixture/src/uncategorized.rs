//! The Uncategorized pseudo category, added up as the server adds it.
use std::collections::BTreeMap;

use fgbudget_pseudo_category::PseudoCategory;

use crate::state::State;
use fgbudget_webui_model::{Month, Uncategorized};

/// What one month's rows without a category add up to: outflows and inflows apart.
#[derive(Clone, Copy, Default)]
pub(super) struct Unfiled {
    pub spent: i64,
    pub count: u32,
    pub received: i64,
    pub received_count: u32,
}

impl State {
    /// Per month, the rows (parts, not splits) of on-budget accounts with no category,
    /// except transfers between on-budget accounts.
    pub(super) fn unfiled(&self) -> BTreeMap<Month, Unfiled> {
        let is_on_budget = |id: &str| {
            let mut accounts = self.accounts.iter();
            accounts.any(|account| account.id == id && account.on_budget)
        };
        let mut months: BTreeMap<Month, Unfiled> = BTreeMap::new();
        for row in &self.transactions {
            let stays = row.transfer_account_id.as_deref().is_some_and(is_on_budget);
            if !is_on_budget(&row.account_id) || stays {
                continue;
            }
            let whole = row.splits.is_empty() && row.category_id.is_none();
            let parts = row.splits.iter().filter(|part| part.category_id.is_none());
            let amounts = whole.then_some(row.amount).into_iter();
            for amount in amounts.chain(parts.map(|part| part.amount)) {
                let month = months.entry(row.date.month()).or_default();
                if amount < 0 {
                    month.spent += amount;
                    month.count += 1;
                } else if amount > 0 {
                    month.received += amount;
                    month.received_count += 1;
                }
            }
        }
        months
    }

    /// The pseudo category's row for `month`, compared with at most `average_months` of the
    /// `earlier` months before it, as a stored category's row is.
    pub(super) fn uncategorized(
        &self,
        month: Month,
        earlier: usize,
        average_months: usize,
    ) -> Uncategorized {
        let months = self.unfiled();
        let of = |month: Month| months.get(&month).copied().unwrap_or_default();
        let counted = i32::try_from(earlier.min(average_months)).unwrap_or(0);
        let recent: i64 = (1..=counted).map(|back| of(month.plus(-back)).spent).sum();
        let (pseudo, shown) = (PseudoCategory::Uncategorized, of(month));
        Uncategorized {
            id: pseudo.id().to_owned(),
            name: pseudo.name().to_owned(),
            pseudo: true,
            spent: shown.spent,
            count: shown.count,
            received: shown.received,
            received_count: shown.received_count,
            previous_spent: if earlier == 0 {
                0
            } else {
                of(month.previous()).spent
            },
            average_spent: recent / i64::from(counted.max(1)),
        }
    }
}
