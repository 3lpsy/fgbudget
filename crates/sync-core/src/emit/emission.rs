use sea_orm::DatabaseTransaction;

use crate::{Applied, Message, SyncError};

/// Messages the server emitted, applied to the live copy in a transaction that is still open.
/// Append `messages` to the group log and its trie, commit that, then `commit` this. Dropping
/// it rolls the live copy and its clock back. While it lives the budget's one connection is
/// taken: read nothing from the budget until it is committed or dropped.
#[derive(Debug)]
pub struct Emission {
    pub(super) txn: DatabaseTransaction,
    pub(super) messages: Vec<Message>,
    pub(super) applied: Applied,
}

impl Emission {
    /// In timestamp order, each later than every message the budget has seen.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// `superseded` counts messages a peer's later write already overrode; `prefs` holds a
    /// `SetPref` for the caller to mirror into `Metadata`.
    pub fn applied(&self) -> &Applied {
        &self.applied
    }

    pub async fn commit(self) -> Result<Vec<Message>, SyncError> {
        self.txn.commit().await?;
        Ok(self.messages)
    }
}
