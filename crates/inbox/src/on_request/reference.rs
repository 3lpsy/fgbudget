use chrono::{DateTime, Utc};
use fgbudget_actual_queries::{QueryError as ReadError, categorized_examples, transaction};
use fgbudget_categorizer::Example;
use fgbudget_writes::{live_file, millis_of};

use super::prepare::saved;
use crate::maintain::MAX_FAILURES_IN_A_ROW;
use crate::suggest::{Answer, Categories, Facts, Names, Reply, ask_all};
use crate::{Inbox, InboxError};

/// One saved transaction a reference job asks about, with the passages that go with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceQuestion {
    pub transaction_id: String,
    pub context: Vec<String>,
}

/// What the model said of one, checked as maintenance checks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceAnswer {
    /// A category the budget has and this amount may take, with the model's confidence.
    Category { category_id: String, confidence: u8 },
    /// It named none, or one this row cannot take.
    Nothing,
    /// No usable reply, retries included, or the model did not answer.
    Failed,
    /// Not asked: no model, a transfer or split, no payee, no categories, or it stopped.
    NotAsked,
}

impl Inbox {
    /// Asks the model about saved transactions with their reference lines, in requests of its
    /// batch size, and stops after several failures in a row. Nothing is stored or applied;
    /// the per-minute limit of people's asks does not apply, as a job bounds its own size.
    pub async fn ask_with_reference(
        &self,
        file_id: &str,
        questions: Vec<ReferenceQuestion>,
        at: DateTime<Utc>,
    ) -> Result<Vec<ReferenceAnswer>, InboxError> {
        let mut answers = vec![ReferenceAnswer::NotAsked; questions.len()];
        let Some(categorizer) = &self.categorizer else {
            return Ok(answers);
        };
        let (file, id) = live_file(&self.db, file_id).await?;
        let (categories, examples, waiting) = {
            let mut lease = self.budgets.lock(&id).await;
            let budget = lease.budget(&file, millis_of(at)).await?;
            let db = budget.db();
            let categories = Categories::load(db).await?;
            let names = Names::load(db).await?;
            let mut waiting: Vec<(usize, i64, Facts)> = Vec::new();
            for (index, question) in questions.into_iter().enumerate() {
                let found = match transaction(db, &question.transaction_id).await {
                    Ok(found) => found,
                    Err(ReadError::Invalid(_)) => None,
                    Err(error) => return Err(error.into()),
                };
                if let Some(found) = found
                    && let Ok(mut facts) = saved(&found, &names)
                {
                    facts.context = question.context;
                    waiting.push((index, found.amount, facts));
                }
            }
            let found = categorized_examples(db, u64::from(self.settings.examples)).await?;
            let examples: Vec<Example> = found
                .into_iter()
                .map(|(payee, category_id)| Example { payee, category_id })
                .collect();
            (categories, examples, waiting)
        };
        let Some(offered) = &categories.offered else {
            return Ok(answers);
        };
        let retries = self.settings.reply_retries;
        let mut failures = 0;
        for chunk in waiting.chunks(categorizer.batch_size().max(1)) {
            if failures >= MAX_FAILURES_IN_A_ROW {
                break;
            }
            let facts: Vec<Facts> = chunk.iter().map(|(_, _, facts)| facts.clone()).collect();
            let names = &categories.names;
            let replies = ask_all(categorizer, offered, names, &examples, facts, retries).await;
            for ((index, amount, _), reply) in chunk.iter().zip(replies) {
                let answer = match reply {
                    Ok(Reply::Answered(Answer::Category(found)))
                        if categories.is_fit_for(&found.category_id, *amount) =>
                    {
                        ReferenceAnswer::Category {
                            category_id: found.category_id,
                            confidence: found.confidence,
                        }
                    }
                    Ok(Reply::Answered(_)) => ReferenceAnswer::Nothing,
                    Ok(Reply::Unusable | Reply::Truncated) | Err(_) => ReferenceAnswer::Failed,
                };
                failures = match answer {
                    ReferenceAnswer::Failed => failures + 1,
                    _ => 0,
                };
                answers[*index] = answer;
            }
        }
        Ok(answers)
    }
}
