use fgbudget_sync_proto::{MessageEnvelope, decode, encode};
use fgbudget_sync_values::deserialize_safe;

use crate::{Message, SyncError};

impl Message {
    /// Reads a logged or received envelope. The timestamp must be canonical; a value tag from
    /// a newer client is kept as `Value::Unknown`, to be logged and deferred.
    pub fn from_envelope(envelope: &MessageEnvelope) -> Result<Self, SyncError> {
        if envelope.is_encrypted {
            return Err(SyncError::Encrypted);
        }
        let content: fgbudget_sync_proto::Message = decode(&envelope.content)?;
        Ok(Self {
            timestamp: envelope.timestamp.parse()?,
            dataset: content.dataset,
            row: content.row,
            column: content.column,
            value: deserialize_safe(&content.value),
        })
    }

    /// The envelope to append to the group log for a message the server emitted.
    pub fn to_envelope(&self) -> Result<MessageEnvelope, SyncError> {
        let content = fgbudget_sync_proto::Message {
            dataset: self.dataset.clone(),
            row: self.row.clone(),
            column: self.column.clone(),
            value: self.encoded_value()?,
        };
        Ok(MessageEnvelope {
            timestamp: self.timestamp.to_string(),
            is_encrypted: false,
            content: encode(&content),
        })
    }
}
