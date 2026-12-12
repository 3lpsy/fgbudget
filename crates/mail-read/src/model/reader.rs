use chrono::NaiveDate;
use fgbudget_categorizer::{ChatRequest, Settings, complete};

use super::schema::{SCHEMA_NAME, schema};
use super::{prompt, reply};
use crate::{Input, ReadError, Reading};

/// What no mail holds, to ask the model whether it answers.
const PROBE_TEXT: &str = "Example Shop\nTea 1.00\nTotal 1.00";

/// The model endpoint and how much of a message it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSettings {
    /// Endpoint, model, key, timeout, retries and the thinking rule. Its own `max_tokens`,
    /// `concurrency` and batching belong to categorization and are not used here.
    pub model: Settings,
    /// For the whole reply; the model's `reasoning_tokens` is added while `thinking` is on.
    pub max_tokens: u32,
    /// Characters of cleaned text sent.
    pub max_input_chars: usize,
    /// How often the model is asked again after a reply that fails validation.
    pub reply_retries: u32,
}

impl ModelSettings {
    pub fn new(model: Settings) -> Self {
        Self {
            model,
            max_tokens: 1024,
            max_input_chars: 8_000,
            reply_retries: 2,
        }
    }

    fn ensure_valid(&self) -> Result<(), ReadError> {
        if !(256..=4096).contains(&self.max_tokens) {
            return Err(ReadError::Setting("max tokens is not 256 to 4096"));
        }
        if !(200..=100_000).contains(&self.max_input_chars) {
            return Err(ReadError::Setting(
                "the input limit is not 200 to 100000 characters",
            ));
        }
        if self.reply_retries > 5 {
            return Err(ReadError::Setting("more than 5 reply retries"));
        }
        Ok(())
    }
}

/// Reads a message with a local model over an HTTP client the caller built. The model only
/// transcribes: every field is validated in Rust and nothing it says decides an id.
#[derive(Debug, Clone)]
pub struct ModelReader {
    http: reqwest::Client,
    settings: ModelSettings,
}

impl ModelReader {
    pub fn new(http: reqwest::Client, settings: ModelSettings) -> Result<Self, ReadError> {
        settings.ensure_valid()?;
        Ok(Self { http, settings })
    }

    pub fn model(&self) -> &str {
        &self.settings.model.model
    }

    /// One reading at temperature 0 with a strict schema. A reply that fails validation is
    /// asked for again `reply_retries` times; nothing of it is kept.
    pub async fn read(&self, input: &Input<'_>) -> Result<Reading, ReadError> {
        self.read_with_context(input, &[]).await
    }

    pub async fn read_with_context(
        &self,
        input: &Input<'_>,
        reference: &[String],
    ) -> Result<Reading, ReadError> {
        if input.text.trim().is_empty() && input.subject.trim().is_empty() {
            return Err(ReadError::NoText);
        }
        let user = prompt::user(input, self.settings.max_input_chars, reference);
        let mut retries = 0;
        loop {
            let refused = match self.ask(user.clone(), input).await {
                Ok(reading) => return Ok(reading),
                Err(error) if !error.is_bad_reply() => return Err(error),
                Err(error) => error,
            };
            if retries >= self.settings.reply_retries {
                return Err(refused);
            }
            retries += 1;
        }
    }

    /// Whether the endpoint answers at all, asked about an invented receipt. An outage while
    /// it answers this is the message's own failure, not the model's.
    pub async fn is_answering(&self, received: NaiveDate) -> bool {
        let probe = Input {
            subject: "",
            sender: None,
            sender_name: None,
            text: PROBE_TEXT,
            received,
        };
        let user = prompt::user(&probe, self.settings.max_input_chars, &[]);
        let answer = self.ask(user, &probe).await;
        !answer.is_err_and(|error| error.is_outage())
    }

    async fn ask(&self, user: String, input: &Input<'_>) -> Result<Reading, ReadError> {
        let chat = ChatRequest {
            system: prompt::SYSTEM,
            user,
            max_tokens: self.settings.max_tokens,
            schema_name: SCHEMA_NAME,
            schema: schema(),
        };
        let content = complete(&self.http, &self.settings.model, chat).await?;
        reply::reading(&content, input.received)
    }
}
