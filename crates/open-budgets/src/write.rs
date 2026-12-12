use fgbudget_orm::{begin_write, file};
use fgbudget_queries::{
    IgnoreRecord, LogEntry, MergeRecord, QueryError, RecurringRecord, append_sync_messages,
    save_ignore_record,
};
use fgbudget_sync_core::{Applied, Change, Message};
use fgbudget_trace_context::{Operation, Unit};

use crate::slot::OpenBudget;
use crate::{Lease, RegistryError};

enum Record {
    Ignore(IgnoreRecord),
    Merge(MergeRecord),
    Recurring(RecurringRecord),
}

impl Lease<'_> {
    /// Applies messages the group's log already holds to the live copy. Applying one twice is
    /// harmless. On a failure the budget is closed, and the next use catches it up from the log.
    pub async fn apply(
        &mut self,
        file: &file::Model,
        messages: &[Message],
        now: u64,
    ) -> Result<Applied, RegistryError> {
        let unit = Unit::new(Operation::SyncApply).with_budget(&file.id);
        unit.run_result(async {
            self.ensure_on_log(file, now).await?;
            // Out of its slot while it changes, the copy of a request that dies here is
            // closed, not behind. These are the messages the log grew by.
            let mut open = self.slot.open.take().ok_or(RegistryError::NotOpen)?;
            open.is_behind = false;
            let applied = self.apply_open(&mut open, messages, now).await;
            self.keep_unless_failed(open, applied).await
        })
        .await
    }

    async fn apply_open(
        &self,
        open: &mut OpenBudget,
        messages: &[Message],
        now: u64,
    ) -> Result<Applied, RegistryError> {
        // Emptied first: whatever the write does, nothing remembered may outlive it.
        open.memo.clear();
        let applied = open.budget.apply(messages, now).await?;
        self.record(open, &applied).await?;
        Ok(applied)
    }

    /// The server's own change: messages stamped by its clock, applied to the live copy and
    /// appended to the group's log, where every client finds them at its next sync. The log
    /// commits before the copy does, so a crash between the two is repaired from the log.
    /// A change a peer's later write already overrides is refused whole, not logged unseen.
    pub async fn emit(
        &mut self,
        file: &file::Model,
        changes: &[Change],
        now: u64,
    ) -> Result<Vec<Message>, RegistryError> {
        self.emit_recorded(file, changes, now, None).await
    }

    /// Records an Ignore or Restore in the same server commit as its Actual messages.
    pub async fn emit_recorded(
        &mut self,
        file: &file::Model,
        changes: &[Change],
        now: u64,
        record: Option<IgnoreRecord>,
    ) -> Result<Vec<Message>, RegistryError> {
        self.emit_with_record(file, changes, now, record.map(Record::Ignore))
            .await
    }

    pub async fn emit_recurring(
        &mut self,
        file: &file::Model,
        changes: &[Change],
        now: u64,
        record: RecurringRecord,
    ) -> Result<(), RegistryError> {
        if changes.is_empty() {
            record.save(&self.registry.db, &file.id).await?;
            return Ok(());
        }
        self.emit_with_record(file, changes, now, Some(Record::Recurring(record)))
            .await
            .map(|_| ())
    }

    /// Records a merge, or its split-apart, in the same server commit as its Actual messages.
    pub async fn emit_merge(
        &mut self,
        file: &file::Model,
        changes: &[Change],
        now: u64,
        record: MergeRecord,
    ) -> Result<(), RegistryError> {
        if changes.is_empty() {
            record.save(&self.registry.db).await?;
            return Ok(());
        }
        self.emit_with_record(file, changes, now, Some(Record::Merge(record)))
            .await
            .map(|_| ())
    }

    async fn emit_with_record(
        &mut self,
        file: &file::Model,
        changes: &[Change],
        now: u64,
        record: Option<Record>,
    ) -> Result<Vec<Message>, RegistryError> {
        let unit = Unit::new(Operation::SyncEmit).with_budget(&file.id);
        unit.run_result(async {
            self.ensure_open(file, now).await?;
            let mut open = self.slot.open.take().ok_or(RegistryError::NotOpen)?;
            let emitted = self
                .emit_open(&mut open, changes, now, &file.id, record)
                .await;
            self.keep_unless_failed(open, emitted).await
        })
        .await
    }

    async fn emit_open(
        &self,
        open: &mut OpenBudget,
        changes: &[Change],
        now: u64,
        file: &str,
        record: Option<Record>,
    ) -> Result<Vec<Message>, RegistryError> {
        open.memo.clear();
        let emission = open.budget.emit(changes, now).await?;
        // A peer's later write of the same cell wins: logging this one would report a change
        // that never shows. Dropping the emission rolls the copy back.
        if emission.applied().superseded > 0 {
            return Err(RegistryError::Superseded);
        }
        let mut entries = Vec::with_capacity(emission.messages().len());
        for message in emission.messages() {
            let envelope = message.to_envelope()?;
            entries.push(LogEntry {
                timestamp: envelope.timestamp,
                content: envelope.content,
            });
        }
        let applied = emission.applied().clone();
        let txn = begin_write(&self.registry.db).await?;
        append_sync_messages(&txn, &open.group_id, &entries).await?;
        match record {
            Some(Record::Recurring(record)) => record.save(&txn, file).await?,
            Some(Record::Merge(record)) => record.save(&txn).await?,
            Some(Record::Ignore(record)) => {
                let expected = match &record {
                    IgnoreRecord::Add(_) => 1.0,
                    IgnoreRecord::Remove(_) => 0.0,
                };
                let mut versions = std::collections::BTreeMap::new();
                for message in emission.messages() {
                    if message.dataset != "transactions"
                        || message.column != "tombstone"
                        || message.value != fgbudget_sync_values::Value::Number(expected)
                    {
                        return Err(QueryError::Invalid("invalid ignore change").into());
                    }
                    versions.insert(message.row.as_str(), message.timestamp.to_string());
                }
                let ids = versions.keys().copied().collect::<Vec<_>>();
                let versions = serde_json::to_string(&versions)
                    .map_err(|_| QueryError::Invalid("invalid ignore versions"))?;
                save_ignore_record(&txn, file, &open.group_id, record, &ids, versions).await?;
            }
            None => {}
        }
        txn.commit().await?;
        let messages = emission.commit().await?;
        self.record(open, &applied).await?;
        Ok(messages)
    }

    /// Puts the budget back in its slot after a write, or closes it when the write failed: a
    /// copy that may be behind its log is reopened and caught up by the next use.
    async fn keep_unless_failed<T>(
        &mut self,
        open: OpenBudget,
        result: Result<T, RegistryError>,
    ) -> Result<T, RegistryError> {
        self.slot.open = Some(open);
        if result.is_err() {
            self.close().await;
        }
        result
    }
}
