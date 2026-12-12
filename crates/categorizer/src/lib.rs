//! Asks a local language model, through an OpenAI-compatible chat completions endpoint, for the
//! category of a transaction or of each line of a receipt. The model only labels: the allowed
//! ids are fixed by the request and checked again on the reply, and no amount comes from it.

mod ask;
mod batch;
mod categorizer;
mod chat;
mod envelope;
mod error;
mod exchange;
mod input;
mod prompt;
mod reply;
mod request;
mod sanitize;
mod settings;
mod shape;
mod transport;

pub use categorizer::Categorizer;
pub use chat::{ChatRequest, complete};
pub use error::{CategorizerError, InputError};
pub use exchange::{exchange, stream_exchange};
pub use input::{Category, CategorySet, Example, LineItem, Transaction};
pub use reply::{Choice, LabeledLine, Suggestion, json_text};
pub use sanitize::{clean, is_invisible};
pub use settings::{ApiKey, Endpoint, Settings};

#[cfg(test)]
mod tests;
