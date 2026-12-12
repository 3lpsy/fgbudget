use fgbudget_actual_orm::message_clock;
use fgbudget_hlc::Timestamp;
use fgbudget_merkle::Trie;
use sea_orm::{ActiveValue::Set, ConnectionTrait, EntityTrait};
use serde::Deserialize;

use crate::error::BudgetFileError;

/// The clock a budget file stores in `messages_clock`: the peer's latest timestamp, whose node is
/// the peer's id, and its trie over every message in `messages_crdt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clock {
    pub timestamp: Timestamp,
    pub merkle: Trie,
}

#[derive(Deserialize)]
struct Stored {
    timestamp: String,
    merkle: Trie,
}

impl Clock {
    /// The client's text: `{"timestamp":"<46 characters>","merkle":<trie>}`.
    pub fn to_json(&self) -> Result<String, BudgetFileError> {
        let merkle = self
            .merkle
            .to_json()
            .map_err(|_| BudgetFileError::InvalidClock)?;
        Ok(format!(
            r#"{{"timestamp":"{}","merkle":{merkle}}}"#,
            self.timestamp
        ))
    }

    pub fn from_json(json: &str) -> Result<Self, BudgetFileError> {
        let stored: Stored =
            serde_json::from_str(json).map_err(|_| BudgetFileError::InvalidClock)?;
        let timestamp = stored
            .timestamp
            .parse()
            .map_err(|_| BudgetFileError::InvalidClock)?;
        Ok(Self {
            timestamp,
            merkle: stored.merkle,
        })
    }
}

/// The stored clock, or `None` in a file no peer has loaded yet.
pub async fn read_clock<C: ConnectionTrait>(db: &C) -> Result<Option<Clock>, BudgetFileError> {
    match message_clock::Entity::find_by_id(1).one(db).await? {
        Some(row) => Clock::from_json(row.clock.as_deref().unwrap_or_default()).map(Some),
        None => Ok(None),
    }
}

/// Stores the clock as the table's only row, `id` 1. Run it in the transaction that changed
/// `messages_crdt`, so the trie never disagrees with the log.
pub async fn write_clock<C: ConnectionTrait>(db: &C, clock: &Clock) -> Result<(), BudgetFileError> {
    let json = clock.to_json()?;
    message_clock::Entity::delete_many().exec(db).await?;
    message_clock::Entity::insert(message_clock::ActiveModel {
        id: Set(1),
        clock: Set(Some(json)),
    })
    .exec_without_returning(db)
    .await?;
    Ok(())
}
