//! API keys: how one is minted, what is kept of it, and who a presented one is.

mod refusal;
mod secret;
mod verifier;

#[cfg(test)]
mod tests;

pub use refusal::KeyRefusal;
pub use secret::{API_KEY_PREFIX, MintedKey, is_api_key, mint};
pub use verifier::ApiKeys;
