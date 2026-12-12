use fgbudget_actual_file::Clock;
use fgbudget_hlc::NodeId;
use sea_orm::{DatabaseConnection, TransactionTrait};

use crate::apply::{Origin, apply_in};
use crate::clock::{ensure_clock, load_clock};
use crate::{Applied, Message, Schema, SyncError, sql};

/// The server's live copy of one budget, open as a sync peer. Synced tables change only
/// through `apply` and `emit`; `db` is for reading.
#[derive(Debug)]
pub struct Budget {
    db: DatabaseConnection,
    schema: Schema,
}

impl Budget {
    /// Takes a budget database from `fgbudget-actual-file` and makes the server's node the
    /// owner of its clock, with the indexes the server reads it through. `node` is the id
    /// generated once for this budget.
    pub async fn open(db: DatabaseConnection, node: NodeId) -> Result<Self, SyncError> {
        let schema = Schema::load(&db).await?;
        ensure_clock(&db, node).await?;
        sql::ensure_indexes(&db).await?;
        Ok(Self { db, schema })
    }

    pub(crate) fn from_parts(db: DatabaseConnection, schema: Schema) -> Self {
        Self { db, schema }
    }

    /// For reads. Writing a synced table through it would leave peers without the change.
    pub fn db(&self) -> &DatabaseConnection {
        &self.db
    }

    pub(crate) fn schema(&self) -> &Schema {
        &self.schema
    }

    /// The stored clock: the server's latest timestamp and its trie over `messages_crdt`.
    pub async fn clock(&self) -> Result<Clock, SyncError> {
        load_clock(&self.db).await
    }

    /// Applies messages from the group log in one transaction, as a client applies what a
    /// sync returns. `now` is wall time in milliseconds. Applying a message twice is harmless.
    pub async fn apply(&self, messages: &[Message], now: u64) -> Result<Applied, SyncError> {
        let txn = self.db.begin().await?;
        let applied = apply_in(&txn, &self.schema, messages, Origin::Remote { now }).await?;
        txn.commit().await?;
        Ok(applied)
    }

    pub async fn close(self) -> Result<(), SyncError> {
        Ok(self.db.close().await?)
    }
}
