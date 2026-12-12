use crate::Applied;

/// How a blob and its group's log fitted together.
#[derive(Debug, Clone, PartialEq)]
pub struct Rebuilt {
    /// What the log added: `recorded` messages the blob lacked, `duplicates` it already held.
    pub applied: Applied,
    /// Deferred messages of the blob that this budget's schema could now take.
    pub replayed: usize,
    /// Messages in the blob's own log that the group log lacks: the uploading client had not
    /// synced them yet. Their effects are in the tables; the client sends them at its next sync.
    pub blob_only: usize,
    /// Whether the blob's stored trie counted exactly the messages in its `messages_crdt`.
    /// The live copy's trie is computed afresh either way.
    pub is_blob_trie_sound: bool,
}

impl Rebuilt {
    /// The blob was a snapshot of a peer that had synced everything it held.
    pub fn is_consistent(&self) -> bool {
        self.blob_only == 0 && self.is_blob_trie_sound
    }
}
