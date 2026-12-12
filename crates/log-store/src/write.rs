use fgbudget_logging::LogEntry;
use sea_orm::sqlx;
use serde_json::Value;

use crate::row::{level_number, request_id};
use crate::{LogStore, StoreError};

impl LogStore {
    /// Appends `entries` in their order, all or none. Their `seq` is not kept: the file
    /// numbers its own rows.
    pub async fn write(&self, entries: &[LogEntry]) -> Result<(), StoreError> {
        if entries.is_empty() {
            return Ok(());
        }
        // IMMEDIATE takes the write lock up front, so the busy timeout waits out the pruner. A
        // deferred one reads first on a new connection, then fails at once if the pruner writes.
        let mut transaction = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        for entry in entries {
            let fields = Value::Object(entry.fields.clone()).to_string();
            sqlx::query(
                "INSERT INTO record (at_ms, level, target, message, request_id, fields)
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(entry.at_ms)
            .bind(level_number(entry.level))
            .bind(&entry.target)
            .bind(&entry.message)
            .bind(request_id(entry))
            .bind(fields)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }
}
