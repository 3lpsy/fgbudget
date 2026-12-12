use futures_util::{StreamExt, stream};

use crate::ask::ask;
use crate::input::MAX_RECEIPT_LINES;
use crate::request::Question;
use crate::{CategorizerError, CategorySet, Example, InputError, LabeledLine, LineItem};
use crate::{Settings, Suggestion, Transaction, batch, prompt, reply, request};

// Room for one `{"line":12,"category":"<id>"}` entry of a receipt reply.
const TOKENS_PER_RECEIPT_LINE: u32 = 32;

/// Asks the model over an HTTP client the caller built, so trust roots are the caller's.
#[derive(Debug, Clone)]
pub struct Categorizer {
    pub(crate) http: reqwest::Client,
    pub(crate) settings: Settings,
}

impl Categorizer {
    pub fn new(http: reqwest::Client, settings: Settings) -> Result<Self, InputError> {
        settings.ensure_valid()?;
        Ok(Self { http, settings })
    }

    /// The model's configured name, for a caller's log line.
    pub fn model(&self) -> &str {
        &self.settings.model
    }

    /// How many transactions share one request of `categorize_batch`.
    pub fn batch_size(&self) -> usize {
        self.settings.batch_size
    }

    /// The model's category for one transaction. `examples` are past decisions (payee to
    /// category) the caller picked as hints; the first 20 that name a known category are used.
    pub async fn categorize(
        &self,
        categories: &CategorySet,
        examples: &[Example],
        transaction: &Transaction,
    ) -> Result<Suggestion, CategorizerError> {
        let user = prompt::categorize(categories, examples, transaction);
        let question = Question {
            system: prompt::SYSTEM,
            user: &user,
            answer_tokens: self.settings.max_tokens,
            schema_name: "category_choice",
            items: 1,
            schema: request::choice_schema(categories),
        };
        let answer = ask(&self.http, &self.settings, &question).await?;
        reply::suggestion(&answer.text, categories).inspect_err(|error| answer.refused(error))
    }

    /// One answer per transaction, in the order given. Up to `batch_size` transactions, within
    /// `batch_max_chars` of their data, share one request, and at most `concurrency` requests
    /// are in flight. One transaction's failure does not stop the others.
    pub async fn categorize_batch(
        &self,
        categories: &CategorySet,
        examples: &[Example],
        transactions: &[Transaction],
    ) -> Vec<Result<Suggestion, CategorizerError>> {
        let sizes: Vec<usize> = transactions
            .iter()
            .map(|transaction| prompt::transaction_line(None, transaction).len())
            .collect();
        let runs = batch::plan(
            &sizes,
            self.settings.batch_size,
            self.settings.batch_max_chars,
        );
        let answered: Vec<Vec<Result<Suggestion, CategorizerError>>> = stream::iter(runs)
            .map(|run| self.categorize_run(categories, examples, &transactions[run]))
            .buffered(self.settings.concurrency)
            .collect()
            .await;
        answered.into_iter().flatten().collect()
    }

    /// A category for each receipt line. The lines returned are the lines given, in order, with
    /// their text and amounts untouched: the model contributes labels and nothing else.
    pub async fn split_receipt(
        &self,
        categories: &CategorySet,
        lines: &[LineItem],
    ) -> Result<Vec<LabeledLine>, CategorizerError> {
        if lines.is_empty() || lines.len() > MAX_RECEIPT_LINES {
            return Err(InputError::LineCount(MAX_RECEIPT_LINES).into());
        }
        // The count is at most 40, so neither step can overflow.
        let line_count = u32::try_from(lines.len()).unwrap_or(u32::MAX);
        let answer_tokens = self
            .settings
            .max_tokens
            .saturating_add(TOKENS_PER_RECEIPT_LINE.saturating_mul(line_count));
        let user = prompt::split_receipt(categories, lines);
        let question = Question {
            system: prompt::SYSTEM,
            user: &user,
            answer_tokens,
            schema_name: "receipt_split",
            items: lines.len(),
            schema: request::split_schema(categories, lines.len()),
        };
        let answer = ask(&self.http, &self.settings, &question).await?;
        reply::labels(&answer.text, categories, lines).inspect_err(|error| answer.refused(error))
    }
}
