//! The protobuf messages of `/sync/sync`, field for field as upstream's `sync.proto`.

mod codec;
mod error;
mod messages;

pub use codec::{decode, encode};
pub use error::DecodeError;
pub use messages::{EncryptedData, Message, MessageEnvelope, SyncRequest, SyncResponse};

#[cfg(test)]
mod tests;
