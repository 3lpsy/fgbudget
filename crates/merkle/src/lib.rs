//! The time-keyed hash trie peers compare to find the messages one of them is missing.

mod deserialize;
mod diff;
mod error;
mod hash;
mod key;
mod murmur3;
mod prune;
mod trie;

pub use error::MerkleError;
pub use hash::timestamp_hash;
pub use trie::Trie;

#[cfg(test)]
mod tests;
