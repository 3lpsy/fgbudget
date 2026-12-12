use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Days, Utc};
use fgbudget_actual_queries::{
    Page, TransactionFilter, accounts, category_groups, payee_names, transaction_count,
    transactions,
};
use fgbudget_orm::transaction_detail::{Column, Entity};
use fgbudget_reference::{JobRule, JobScope, NumericDates};
use fgbudget_writes::{day_of, live_file, millis_of, naive_day};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

use crate::{Candidate, JobError, ReferenceJobs};

/// The longest range one job may look at.
const MAX_RANGE_DAYS: u64 = 366;
/// The most ids one details query names.
const DETAILS_BATCH: usize = 500;

fn filter(scope: &JobScope) -> Result<TransactionFilter, JobError> {
    let last = scope.from.checked_add_days(Days::new(MAX_RANGE_DAYS));
    if scope.to < scope.from || last.is_none_or(|last| scope.to > last) {
        return Err(JobError::Invalid(
            "a range runs forward over at most 366 days",
        ));
    }
    let day = |day| day_of(day).map_err(|_| JobError::Invalid("a day is outside the calendar"));
    Ok(TransactionFilter {
        account: scope.account_id.clone(),
        from: Some(day(scope.from)?),
        to: Some(day(scope.to)?),
        uncategorized: !scope.include_categorized,
        ..TransactionFilter::default()
    })
}

impl ReferenceJobs {
    /// Checks a job before it starts: the range, that every rule's category is the budget's,
    /// and that the range holds no more than a job may look at. Returns how many it holds.
    pub async fn check(
        &self,
        file_id: &str,
        scope: &JobScope,
        rules: &[JobRule],
        at: DateTime<Utc>,
    ) -> Result<u64, JobError> {
        let filter = filter(scope)?;
        let (file, id) = live_file(&self.db, file_id).await?;
        let mut lease = self.budgets.read(&id).await;
        let budget = lease.budget(&file, millis_of(at)).await?;
        let db = budget.db();
        let live: HashSet<String> = category_groups(db)
            .await?
            .into_iter()
            .flat_map(|group| group.categories.into_iter().map(|category| category.id))
            .collect();
        if rules.iter().any(|rule| !live.contains(&rule.category_id)) {
            return Err(JobError::Invalid(
                "a rule names a category the budget does not have",
            ));
        }
        if let Some(account) = &scope.account_id {
            let found = accounts(db).await?;
            if !found
                .iter()
                .any(|known| &known.id == account && !known.offbudget)
            {
                return Err(JobError::Invalid(
                    "the account is not one of the budget's on-budget accounts",
                ));
            }
        }
        let found = transaction_count(db, &filter).await?;
        let most = self.settings.job_max_transactions;
        if found > u64::from(most) {
            return Err(JobError::TooMany { found, most });
        }
        Ok(found)
    }

    /// The transactions a job looks at: on-budget, neither transfers nor splits nor their
    /// parts, each with its payee's name and the text an order number is looked for in.
    pub(crate) async fn candidates(
        &self,
        file_id: &str,
        scope: &JobScope,
        at: DateTime<Utc>,
    ) -> Result<(Vec<Candidate>, NumericDates), JobError> {
        let filter = filter(scope)?;
        let most = self.settings.job_max_transactions;
        let (file, id) = live_file(&self.db, file_id).await?;
        let (mut found, dates) = {
            let mut lease = self.budgets.read(&id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            let db = budget.db();
            let count = transaction_count(db, &filter).await?;
            if count > u64::from(most) {
                return Err(JobError::TooMany { found: count, most });
            }
            let off: HashSet<String> = accounts(db)
                .await?
                .into_iter()
                .filter(|account| account.offbudget)
                .map(|account| account.id)
                .collect();
            let names: HashMap<String, String> = payee_names(db)
                .await?
                .into_iter()
                .map(|payee| (payee.id, payee.name))
                .collect();
            let page = Page {
                limit: most.max(1),
                after: None,
            };
            let rows = transactions(db, &filter, &page).await?.transactions;
            let dates = self.settings.dates.for_live(db).await?;
            let candidates = rows
                .into_iter()
                .filter(|row| row.transfer_id.is_none() && row.transfer_account.is_none())
                .filter(|row| !row.is_parent && !row.is_child)
                .filter(|row| {
                    row.account
                        .as_ref()
                        .is_some_and(|account| !off.contains(account))
                })
                .filter_map(|row| {
                    let payee = row.payee.as_ref().and_then(|id| names.get(id)).cloned();
                    Some(Candidate {
                        date: naive_day(row.date)?,
                        amount_minor: row.amount,
                        payee: payee.or(row.imported_payee).unwrap_or_default(),
                        category_id: row.category,
                        searchable: row.notes.unwrap_or_default().to_uppercase(),
                        id: row.id,
                    })
                })
                .collect::<Vec<_>>();
            (candidates, dates)
        };
        self.add_details(file_id, &mut found).await?;
        Ok((found, dates))
    }

    // A transaction's details text, kept beside the budget, may hold its order number.
    async fn add_details(&self, file_id: &str, found: &mut [Candidate]) -> Result<(), JobError> {
        let mut texts: HashMap<String, String> = HashMap::new();
        let ids: Vec<String> = found.iter().map(|candidate| candidate.id.clone()).collect();
        for batch in ids.chunks(DETAILS_BATCH) {
            let rows = Entity::find()
                .filter(Column::FileId.eq(file_id))
                .filter(Column::TransactionId.is_in(batch.iter().map(String::as_str)))
                .all(&self.db)
                .await?;
            texts.extend(rows.into_iter().map(|row| (row.transaction_id, row.text)));
        }
        for candidate in found {
            if let Some(text) = texts.get(&candidate.id) {
                candidate.searchable.push('\n');
                candidate.searchable.push_str(&text.to_uppercase());
            }
        }
        Ok(())
    }
}
