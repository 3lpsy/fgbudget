use std::ops::Range;

use crate::ask::ask;
use crate::request::{self, Question};
use crate::{Categorizer, CategorizerError, CategorySet, Example, Suggestion, Transaction};
use crate::{prompt, reply};

/// Splits transactions into the runs one question each asks about: at most `batch_size` of
/// them, and at most `max_chars` of their data, though a run always holds at least one.
/// `sizes` is each transaction's length as the model reads it.
pub(crate) fn plan(sizes: &[usize], batch_size: usize, max_chars: usize) -> Vec<Range<usize>> {
    let mut runs = Vec::new();
    let (mut start, mut chars) = (0, 0_usize);
    for (index, size) in sizes.iter().enumerate() {
        let is_full = index - start >= batch_size.max(1) || chars.saturating_add(*size) > max_chars;
        if is_full && index > start {
            runs.push(start..index);
            (start, chars) = (index, 0);
        }
        chars = chars.saturating_add(*size);
    }
    if start < sizes.len() {
        runs.push(start..sizes.len());
    }
    runs
}

/// The label of the transaction at `index` of one question. It is a position, not an id of
/// the budget: nothing the model is told names a row.
fn label(index: usize) -> String {
    format!("t{}", index + 1)
}

impl Categorizer {
    /// The answers for one run. A run of one is asked exactly as `categorize` asks. A run of
    /// several is one question; whatever it leaves unanswered, or all of it when its reply is
    /// not the requested JSON, is asked again one transaction at a time.
    pub(crate) async fn categorize_run(
        &self,
        categories: &CategorySet,
        examples: &[Example],
        run: &[Transaction],
    ) -> Vec<Result<Suggestion, CategorizerError>> {
        if let [only] = run {
            return vec![self.categorize(categories, examples, only).await];
        }
        let found = match self.categorize_many(categories, examples, run).await {
            Ok(found) => found,
            // A reply that is not the JSON asked for, or was cut short: each is asked alone.
            Err(
                error @ (CategorizerError::MalformedReply(_)
                | CategorizerError::TruncatedReply { .. }),
            ) => {
                // At debug: each transaction is asked again alone, and the caller counts.
                tracing::debug!(%error, items = run.len(), "a batched reply was unusable");
                run.iter().map(|_| None).collect()
            }
            // The endpoint itself failed: asking again at once would fail the same way.
            Err(error) => return run.iter().map(|_| Err(error.clone())).collect(),
        };
        let mut answers = Vec::with_capacity(run.len());
        for (transaction, suggestion) in run.iter().zip(found) {
            answers.push(match suggestion {
                Some(suggestion) => Ok(suggestion),
                None => self.categorize(categories, examples, transaction).await,
            });
        }
        answers
    }

    /// One question about several transactions. `None` is a transaction the reply left out.
    async fn categorize_many(
        &self,
        categories: &CategorySet,
        examples: &[Example],
        run: &[Transaction],
    ) -> Result<Vec<Option<Suggestion>>, CategorizerError> {
        let labels: Vec<String> = (0..run.len()).map(label).collect();
        let labeled: Vec<(String, &Transaction)> = labels.iter().cloned().zip(run).collect();
        // The run is at most 50 long, so the product stays far inside a u32.
        let count = u32::try_from(run.len()).unwrap_or(u32::MAX);
        let user = prompt::categorize_many(categories, examples, &labeled);
        let question = Question {
            system: prompt::SYSTEM,
            user: &user,
            answer_tokens: self.settings.max_tokens.saturating_mul(count),
            schema_name: "category_choices",
            items: run.len(),
            schema: request::choices_schema(categories, &labels),
        };
        let answer = ask(&self.http, &self.settings, &question).await?;
        reply::suggestions(&answer.text, categories, &labels)
            .inspect_err(|error| answer.refused(error))
    }
}
