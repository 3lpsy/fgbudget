use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{Transaction, transaction};
use fgbudget_orm::inbox_item::{self, Kind, STATE_OPEN};
use fgbudget_queries::{find_inbox_item, refresh_inbox_payload};
use fgbudget_writes::{live_file, millis_of};

use super::{AskError, Question};
use crate::payload::{CategorizePayload, write};
use crate::suggest::{Answer, Categories, Reply, ask};
use crate::{Inbox, InboxError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RescanSkip {
    NotFound,
    WrongKind,
    Changed,
    NotApplicable,
    ModelFailed,
}

#[derive(Debug, Default)]
pub struct Rescanned {
    pub refreshed: u32,
    pub skipped: Vec<(String, RescanSkip)>,
}

impl Inbox {
    pub async fn rescan(
        &self,
        file_id: &str,
        ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<Rescanned, AskError> {
        let model = self.categorizer.as_ref().ok_or(AskError::Disabled)?;
        let _turn = self.asks.enter(file_id).await?;
        let (file, file_key) = live_file(&self.db, file_id)
            .await
            .map_err(InboxError::from)?;
        let mut done = Rescanned::default();
        let mut selected = Vec::new();
        {
            let mut lease = self.budgets.read(&file_key).await;
            let budget = lease
                .budget(&file, millis_of(at))
                .await
                .map_err(InboxError::from)?;
            let mut seen = HashSet::new();
            for id in ids {
                if !seen.insert(id) {
                    continue;
                }
                let item = find_inbox_item(&self.db, file_id, id)
                    .await
                    .map_err(InboxError::from)?;
                let Some(item) = item.filter(|item| item.state == STATE_OPEN) else {
                    done.skipped.push((id.clone(), RescanSkip::NotFound));
                    continue;
                };
                if Kind::parse(&item.kind) != Some(Kind::Categorize) {
                    done.skipped.push((id.clone(), RescanSkip::WrongKind));
                    continue;
                }
                let about = transaction(budget.db(), &item.transaction_id)
                    .await
                    .map_err(InboxError::from)?;
                match about.filter(is_eligible) {
                    Some(about) => selected.push((item, about)),
                    None => done.skipped.push((id.clone(), RescanSkip::NotApplicable)),
                }
            }
        }
        let questions = selected
            .iter()
            .map(|(_, about)| Question::Saved(about.id.clone()))
            .collect();
        let mut prepared = self.prepare(&file, &file_key, questions, at).await?;
        let facts = prepared
            .rows
            .iter_mut()
            .filter_map(|row| row.facts.as_mut().ok())
            .collect::<Vec<_>>();
        self.asks.spend(file_id, facts.len(), at)?;
        self.add_context(file_id, at, facts).await;
        let mut failures = 0;
        for ((item, about), row) in selected.into_iter().zip(prepared.rows) {
            let (Ok(facts), Some(offered)) = (row.facts, prepared.categories.offered.as_ref())
            else {
                done.skipped.push((item.id, RescanSkip::NotApplicable));
                continue;
            };
            if failures >= crate::maintain::MAX_FAILURES_IN_A_ROW {
                done.skipped.push((item.id, RescanSkip::ModelFailed));
                continue;
            }
            let answer = ask(
                model,
                offered,
                &prepared.categories.names,
                &prepared.examples,
                facts,
                self.settings.reply_retries,
            )
            .await;
            let Ok(Reply::Answered(answer)) = answer else {
                failures += 1;
                done.skipped.push((item.id, RescanSkip::ModelFailed));
                continue;
            };
            if matches!(answer, Answer::Unknown) {
                failures += 1;
                done.skipped.push((item.id, RescanSkip::ModelFailed));
                continue;
            }
            failures = 0;
            let mut lease = self.budgets.lock(&file_key).await;
            let budget = lease
                .budget(&file, millis_of(at))
                .await
                .map_err(InboxError::from)?;
            let current = transaction(budget.db(), &about.id)
                .await
                .map_err(InboxError::from)?;
            let current_item = find_inbox_item(&self.db, file_id, &item.id)
                .await
                .map_err(InboxError::from)?;
            if current.as_ref() != Some(&about) || !is_unchanged(&item, current_item.as_ref()) {
                done.skipped.push((item.id, RescanSkip::Changed));
                continue;
            }
            let categories = Categories::load(budget.db()).await?;
            let suggestion = answer.into_suggestion();
            if suggestion.as_ref().is_some_and(|suggestion| {
                !categories.is_fit_for(&suggestion.category_id, about.amount)
            }) {
                done.skipped.push((item.id, RescanSkip::Changed));
                continue;
            }
            let payload = write(&CategorizePayload {
                suggestion,
                is_settled: true,
            })?;
            if refresh_inbox_payload(&self.db, &item, payload)
                .await
                .map_err(InboxError::from)?
            {
                done.refreshed += 1;
            } else {
                done.skipped.push((item.id, RescanSkip::Changed));
            }
        }
        Ok(done)
    }
}

fn is_eligible(about: &Transaction) -> bool {
    about.category.is_none()
        && !about.is_parent
        && !about.is_child
        && about.transfer_id.is_none()
        && about.transfer_account.is_none()
}

fn is_unchanged(before: &inbox_item::Model, after: Option<&inbox_item::Model>) -> bool {
    after.is_some_and(|after| after.state == STATE_OPEN && after.payload == before.payload)
}
