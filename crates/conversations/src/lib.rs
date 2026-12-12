//! The assistant's stored conversations: each one person's, about one budget, read and
//! changed only through its owner, and deleted after its retention.

mod error;
mod message;
mod store;
mod text;
mod upkeep;

#[cfg(test)]
mod tests;

pub use error::ConversationError;
pub use message::{Message, NewMessage, Role};
pub use store::{Conversation, Conversations, Owner};
pub use text::{MAX_TEXT_CHARS, MAX_TITLE_CHARS, cleaned, title};
