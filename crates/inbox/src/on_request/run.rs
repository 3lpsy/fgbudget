use chrono::{DateTime, Utc};
use fgbudget_categorizer::CategorizerError;
use fgbudget_orm::inbox_item::{Kind, STATE_OPEN};
use fgbudget_queries::{find_inbox_finding, set_inbox_payload};
use fgbudget_writes::live_file;

use super::{AskError, Proposal, Question, Unanswered};
use crate::maintain::MAX_FAILURES_IN_A_ROW;
use crate::payload::{CategorizePayload, StoredSuggestion, write};
use crate::suggest::{Answer, Categories, Reply, ask};
use crate::{Inbox, InboxError};

fn unanswered(error: &CategorizerError) -> Unanswered {
    match error {
        CategorizerError::MalformedReply(_)
        | CategorizerError::TruncatedReply { .. }
        | CategorizerError::TooLarge(_) => Unanswered::Unusable,
        CategorizerError::Timeout => Unanswered::Unavailable { is_timeout: true },
        _ => Unanswered::Unavailable { is_timeout: false },
    }
}

fn none(reason: &str) -> Proposal {
    Proposal {
        category_id: None,
        category_name: None,
        is_sure: false,
        confidence: 0,
        reason: reason.to_owned(),
    }
}

impl Inbox {
    /// Asks the model about each transaction a person named, in order, one at a time, with
    /// the prompt, examples and checks of a maintenance run, and applies nothing. With
    /// `may_store`, a suggestion for a transaction whose `categorize` item is open is kept
    /// on that item, as maintenance keeps one. The budget file is never written.
    pub async fn suggest(
        &self,
        file_id: &str,
        questions: Vec<Question>,
        may_store: bool,
        at: DateTime<Utc>,
    ) -> Result<Vec<Result<Proposal, Unanswered>>, AskError> {
        self.ask_each(file_id, questions, (may_store, true), at)
            .await
    }

    /// What `suggest` answers, for a background caller such as mail: like maintenance, it
    /// takes no person's turn and spends none of their questions a minute. Nothing is stored.
    pub async fn suggest_in_background(
        &self,
        file_id: &str,
        questions: Vec<Question>,
        at: DateTime<Utc>,
    ) -> Result<Vec<Result<Proposal, Unanswered>>, AskError> {
        self.ask_each(file_id, questions, (false, false), at).await
    }

    async fn ask_each(
        &self,
        file_id: &str,
        questions: Vec<Question>,
        (may_store, is_person): (bool, bool),
        at: DateTime<Utc>,
    ) -> Result<Vec<Result<Proposal, Unanswered>>, AskError> {
        let Some(categorizer) = &self.categorizer else {
            return Err(AskError::Disabled);
        };
        let (file, id) = live_file(&self.db, file_id)
            .await
            .map_err(InboxError::from)?;
        let mut prepared = self.prepare(&file, &id, questions, at).await?;
        let asking_rows: Vec<_> = prepared
            .rows
            .iter_mut()
            .filter_map(|row| row.facts.as_mut().ok())
            .collect();
        let asking = asking_rows.len();
        self.add_context(&file.id, at, asking_rows).await;
        let Some(offered) = prepared.categories.offered.as_ref().filter(|_| asking > 0) else {
            let rows = prepared.rows.into_iter();
            return Ok(rows
                .map(|row| Err(row.facts.err().unwrap_or(Unanswered::NotFound)))
                .collect());
        };
        // The lease is not held while the model is asked; the turn keeps people's requests in
        // line and the minute bounds them. Background work takes neither, as maintenance.
        let _turn = if is_person {
            let turn = self.asks.enter(&file.id).await?;
            self.asks.spend(&file.id, asking, at)?;
            Some(turn)
        } else {
            None
        };
        let names = &prepared.categories.names;
        let retries = self.settings.reply_retries;
        let mut answers = Vec::with_capacity(prepared.rows.len());
        // Set once the model is down, or failed several rows in a row: the rest are not asked.
        let mut stopped = None;
        let mut failures = 0;
        for row in prepared.rows {
            let facts = match (row.facts, stopped) {
                (Err(why), _) | (Ok(_), Some(why)) => {
                    answers.push(Err(why));
                    continue;
                }
                (Ok(facts), None) => facts,
            };
            let asked = ask(
                categorizer,
                offered,
                names,
                &prepared.examples,
                facts,
                retries,
            );
            let why = match asked.await {
                Ok(Reply::Answered(answer)) => {
                    failures = 0;
                    let (proposal, kept) = self.proposal(answer, row.amount, &prepared.categories);
                    if let (true, Some(about), Some(kept)) = (may_store, &row.transaction, kept) {
                        self.remember(&file.id, about, kept).await?;
                    }
                    answers.push(Ok(proposal));
                    continue;
                }
                Ok(Reply::Unusable | Reply::Truncated) => Unanswered::Unusable,
                Err(error) => {
                    // The model call's own `outbound call failed` already warns of this failure.
                    tracing::debug!(error = %error, "the categorizer did not answer a request");
                    unanswered(&error)
                }
            };
            failures += 1;
            let is_down = matches!(why, Unanswered::Unavailable { .. });
            if is_down || failures >= MAX_FAILURES_IN_A_ROW {
                stopped = Some(why);
            }
            answers.push(Err(why));
        }
        Ok(answers)
    }

    /// What a person is shown for an answer, and the suggestion to keep when it names a
    /// category the budget lets this amount take.
    fn proposal(
        &self,
        answer: Answer,
        amount: i64,
        categories: &Categories,
    ) -> (Proposal, Option<StoredSuggestion>) {
        let suggestion = match answer {
            Answer::Category(suggestion) => suggestion,
            Answer::Nothing => return (none("The model found no category that fits"), None),
            Answer::Unknown => {
                let reason = "The model named a category this budget does not have";
                return (none(reason), None);
            }
        };
        if !categories.is_fit_for(&suggestion.category_id, amount) {
            let reason = "The model chose a category this transaction cannot be filed under";
            return (none(reason), None);
        }
        let proposal = Proposal {
            category_name: categories.names.get(&suggestion.category_id).cloned(),
            category_id: Some(suggestion.category_id.clone()),
            is_sure: suggestion.confidence >= self.settings.sure_confidence,
            confidence: suggestion.confidence,
            reason: suggestion.reason.clone(),
        };
        (proposal, Some(suggestion))
    }

    /// Keeps a suggestion on the transaction's open `categorize` item, settled, so the
    /// inbox shows it and maintenance does not ask again. Without an open item: nothing.
    async fn remember(
        &self,
        file_id: &str,
        transaction_id: &str,
        suggestion: StoredSuggestion,
    ) -> Result<(), InboxError> {
        let kind = Kind::Categorize;
        let finding = find_inbox_finding(&self.db, file_id, kind, transaction_id, "").await?;
        let Some(item) = finding.filter(|item| item.state == STATE_OPEN) else {
            return Ok(());
        };
        let payload = CategorizePayload {
            suggestion: Some(suggestion),
            is_settled: true,
        };
        set_inbox_payload(&self.db, item, write(&payload)?).await?;
        Ok(())
    }
}
