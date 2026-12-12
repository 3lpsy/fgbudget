use chrono::{DateTime, Utc};
use fgbudget_categorizer::{CategorizerError, Example};
use fgbudget_writes::live_file;

use crate::payload::CategorizePayload;
use crate::scan::Candidate;
use crate::suggest::{Answer, Categories, Reply, ask_all};
use crate::{Inbox, InboxError};

/// What one maintenance run did for one file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Maintained {
    /// Items opened for a person.
    pub opened: u32,
    /// Suggestions applied without asking, which only happens when the settings allow it.
    pub applied: u32,
    /// Items closed because their transaction is gone or was categorized elsewhere.
    pub closed: u32,
    /// Transactions the model answered about, with a category or with none to offer.
    pub answered: u32,
    /// Transactions the model could not be asked about: no answer, or an error from it.
    pub unanswered: u32,
    /// Transactions whose every reply, retries included, was unusable.
    pub unusable: u32,
    /// Transactions the model ran out of tokens on before it answered.
    pub truncated: u32,
    /// Transactions not asked about because the model had just failed several in a row.
    pub skipped: u32,
    /// Of the answered: a category the budget lets the amount take.
    pub accepted: u32,
    /// Of the answered: the model's own "none fits".
    pub declined: u32,
    /// Of the answered: a category that was not offered, or does not fit the amount.
    pub unfit: u32,
    /// Items written with a suggestion, from the model or from the budget's history.
    pub suggested: u32,
}

impl Maintained {
    /// Transactions the model was asked about, whatever came of it.
    pub fn asked(&self) -> u32 {
        self.answered + self.unanswered + self.unusable + self.truncated
    }

    /// One warning a run for replies that were of no use, with the count of each reason.
    /// Each reply's own line is at debug.
    fn warn_rejected(&self, model: &str) {
        if self.unanswered + self.unusable + self.truncated + self.unfit == 0 {
            return;
        }
        tracing::warn!(
            model,
            model_asked = self.asked(),
            model_answered = self.answered,
            model_unanswered = self.unanswered,
            model_unusable = self.unusable,
            model_truncated = self.truncated,
            model_unfit = self.unfit,
            model_skipped = self.skipped,
            "categorizer replies rejected"
        );
    }
}

/// After this many transactions in a row without a usable answer, a run stops asking.
pub(crate) const MAX_FAILURES_IN_A_ROW: u32 = 3;

/// What became of the model's question about one candidate.
enum Asked {
    /// History had a suggestion, or there was nothing to ask about or nobody to ask.
    No,
    /// The model had just failed several in a row.
    Skipped,
    Replied(Result<Reply, CategorizerError>),
}

impl Inbox {
    /// Closes items that no longer apply, then opens one per transaction still uncategorized
    /// after the rules, with a suggestion from history or the model, never under the lease. A
    /// model that fails several in a row is left alone for the run: those items open
    /// unsettled and the next run asks.
    pub async fn maintain(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
    ) -> Result<Maintained, InboxError> {
        let (file, id) = live_file(&self.db, file_id).await?;
        let scan = self.scan(&file, &id, at).await?;
        let mut done = Maintained {
            closed: scan.closed,
            ..Maintained::default()
        };
        let mut candidates = scan.candidates;
        let (categories, examples) = (&scan.categories, &scan.examples);
        let asked = self
            .model_replies(file_id, at, &mut candidates, categories, examples)
            .await;
        for (candidate, asked) in candidates.into_iter().zip(asked) {
            let mut payload = CategorizePayload {
                suggestion: candidate.from_history,
                is_settled: matches!(asked, Asked::No | Asked::Replied(Ok(Reply::Answered(_)))),
            };
            match asked {
                Asked::Replied(Ok(Reply::Answered(answer))) => {
                    // The model's word is checked against the budget, not taken.
                    let amount = candidate.transaction.amount;
                    let is_declined = matches!(answer, Answer::Nothing);
                    payload.suggestion = answer.into_suggestion().filter(|suggestion| {
                        scan.categories.is_fit_for(&suggestion.category_id, amount)
                    });
                    done.answered += 1;
                    match (&payload.suggestion, is_declined) {
                        (Some(_), _) => done.accepted += 1,
                        (None, true) => done.declined += 1,
                        (None, false) => done.unfit += 1,
                    }
                }
                Asked::Replied(Ok(Reply::Unusable)) => done.unusable += 1,
                Asked::Replied(Ok(Reply::Truncated)) => done.truncated += 1,
                Asked::Replied(Err(error)) => {
                    // One line a transaction at debug; the run's warning carries the count.
                    tracing::debug!(error = %error, "the categorizer did not answer");
                    done.unanswered += 1;
                }
                Asked::Skipped => done.skipped += 1,
                Asked::No => {}
            }
            let has_suggestion = payload.suggestion.is_some();
            let is_applied = self
                .place(
                    &file,
                    &id,
                    &candidate.transaction,
                    candidate.open,
                    &payload,
                    at,
                )
                .await?;
            match is_applied {
                Some(true) => done.applied += 1,
                Some(false) => done.opened += 1,
                None => {}
            }
            if has_suggestion && is_applied.is_some() {
                done.suggested += 1;
            }
        }
        if let Some(categorizer) = &self.categorizer {
            done.warn_rejected(categorizer.model());
        }
        Ok(done)
    }

    /// What the model says of every candidate history has nothing for, one entry per
    /// candidate. While the model has not just answered, one request's worth is asked at a
    /// time, and after `MAX_FAILURES_IN_A_ROW` the rest are skipped; once it answers, all
    /// that remain are asked together so they share requests.
    async fn model_replies(
        &self,
        file_id: &str,
        at: DateTime<Utc>,
        candidates: &mut [Candidate],
        categories: &Categories,
        examples: &[Example],
    ) -> Vec<Asked> {
        let mut replies: Vec<Asked> = candidates.iter().map(|_| Asked::No).collect();
        let (Some(categorizer), Some(offered)) = (&self.categorizer, &categories.offered) else {
            return replies;
        };
        let mut waiting = Vec::new();
        for (index, candidate) in candidates.iter_mut().enumerate() {
            if candidate.from_history.is_none()
                && let Some(facts) = candidate.facts.take()
            {
                waiting.push((index, facts));
            }
        }
        // The shelf is read only when the model is about to be asked.
        self.add_context(
            file_id,
            at,
            waiting.iter_mut().map(|(_, facts)| facts).collect(),
        )
        .await;
        let mut waiting = waiting.into_iter();
        // How many in a row had no usable answer; None once the last answer was usable.
        let mut failures = Some(0_u32);
        loop {
            let together = match failures {
                Some(failed) if failed >= MAX_FAILURES_IN_A_ROW => break,
                Some(_) => categorizer.batch_size(),
                None => usize::MAX,
            };
            let (asked, facts): (Vec<usize>, Vec<_>) = waiting.by_ref().take(together).unzip();
            if asked.is_empty() {
                break;
            }
            let retries = self.settings.reply_retries;
            let names = &categories.names;
            let answers = ask_all(categorizer, offered, names, examples, facts, retries).await;
            for (index, answer) in asked.into_iter().zip(answers) {
                failures = match (&answer, failures) {
                    (Ok(Reply::Answered(_)), _) => None,
                    (_, failed) => Some(failed.unwrap_or(0) + 1),
                };
                replies[index] = Asked::Replied(answer);
            }
        }
        for (index, _) in waiting {
            replies[index] = Asked::Skipped;
        }
        replies
    }
}
