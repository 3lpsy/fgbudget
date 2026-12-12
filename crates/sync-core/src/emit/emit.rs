use std::collections::{HashMap, HashSet};

use fgbudget_hlc::Timestamp;
use fgbudget_sync_values::Value;
use sea_orm::{ConnectionTrait, TransactionTrait};

use super::stamp::next;
use crate::apply::{Origin, PREFS, apply_in};
use crate::clock::load_clock;
use crate::error::ValueKind;
use crate::schema::Table;
use crate::{Budget, Change, Emission, Message, Schema, SyncError, sql};

const TOMBSTONE: &str = "tombstone";
const PREF_COLUMN: &str = "value";

impl Budget {
    /// Turns changes into messages with the server's clock and applies them to the live copy
    /// through the same path a peer's messages take. Nothing is committed until the returned
    /// `Emission` is. `now` is wall time in milliseconds.
    pub async fn emit(&self, changes: &[Change], now: u64) -> Result<Emission, SyncError> {
        let txn = self.db().begin().await?;
        let mut clock = load_clock(&txn).await?.timestamp;
        let mut cells = Cells::new(self.schema());
        cells.look_up(&txn, changes).await?;
        for change in changes {
            cells.add(change)?;
        }
        if cells.found.is_empty() {
            return Err(SyncError::EmptyChange);
        }
        let categories = cells
            .found
            .iter()
            .filter(|(dataset, id, column, _)| {
                dataset == "transactions"
                    && column == "category"
                    && !cells.created.contains(&("transactions", id.clone()))
            })
            .map(|(_, id, _, _)| id.as_str())
            .collect();
        let mut prior = super::categories::unlogged_categories(&txn, categories).await?;
        // A new transaction starts uncategorized. An existing row needs its own recorded
        // category history or the observed value above; an account edit proves neither.
        for (dataset, id) in &cells.created {
            if *dataset == "transactions" {
                prior.insert(id.clone(), None);
            }
        }
        let mut messages = Vec::with_capacity(cells.found.len());

        for (dataset, row, column, value) in cells.found {
            if dataset == "transactions"
                && column == "category"
                && let Some(old) = prior.remove(&row)
            {
                let before = old.map_or(Value::Null, Value::String);
                if value != before {
                    // This first local change supplies the observed baseline along with its new
                    // value. The two cells are ordered and committed together in the usual log.
                    clock = next(&clock, now)?;
                    messages.push(message(
                        clock,
                        dataset.clone(),
                        row.clone(),
                        column.clone(),
                        before,
                    ));
                }
            }
            clock = next(&clock, now)?;
            messages.push(message(clock, dataset, row, column, value));
        }
        let origin = Origin::Local { clock };
        let applied = apply_in(&txn, self.schema(), &messages, origin).await?;
        Ok(Emission {
            txn,
            messages,
            applied,
        })
    }
}

fn message(
    timestamp: Timestamp,
    dataset: String,
    row: String,
    column: String,
    value: Value,
) -> Message {
    Message {
        timestamp,
        dataset,
        row,
        column,
        value,
    }
}

/// The validated cells of a batch of changes, in order, with the rows the batch names that
/// exist and the rows it creates.
struct Cells<'a> {
    schema: &'a Schema,
    found: Vec<(String, String, String, Value)>,
    existing: HashSet<(&'a str, String)>,
    created: HashSet<(&'a str, String)>,
}

impl<'a> Cells<'a> {
    fn new(schema: &'a Schema) -> Self {
        Self {
            schema,
            found: Vec::new(),
            existing: HashSet::new(),
            created: HashSet::new(),
        }
    }

    /// Finds which rows the changes name exist, a table at a time: asking row by row costs
    /// a statement per change, and a reconciliation changes thousands.
    async fn look_up<C: ConnectionTrait>(
        &mut self,
        db: &C,
        changes: &[Change],
    ) -> Result<(), SyncError> {
        let mut named: HashMap<Table<'a>, Vec<&str>> = HashMap::new();
        for change in changes {
            let (table, id) = match change {
                Change::Insert { table, id, .. }
                | Change::Update { table, id, .. }
                | Change::Tombstone { table, id } => (table, id),
                Change::SetPref { .. } => continue,
            };
            // An unknown table is refused when its change is read.
            if let Some(table) = self.schema.table(table) {
                named.entry(table).or_default().push(id);
            }
        }
        for (table, ids) in named {
            for id in sql::existing_rows(db, table, &ids).await? {
                self.existing.insert((table.name(), id));
            }
        }
        Ok(())
    }

    fn add(&mut self, change: &Change) -> Result<(), SyncError> {
        match change {
            Change::Insert { table, id, columns } => {
                let table = self.row(table, id, false)?;
                self.created.insert((table.name(), id.clone()));
                self.columns(table, id, columns)
            }
            Change::Update { table, id, columns } => {
                let table = self.row(table, id, true)?;
                self.columns(table, id, columns)
            }
            Change::Tombstone { table, id } => {
                let table = self.row(table, id, true)?;
                let deleted = [(TOMBSTONE.to_owned(), Value::Number(1.0))];
                self.columns(table, id, &deleted)
            }
            Change::SetPref { key, value } => {
                ensure_sendable(value)?;
                if key.is_empty() {
                    return Err(SyncError::EmptyChange);
                }
                let cell = (
                    PREFS.to_owned(),
                    key.clone(),
                    PREF_COLUMN.to_owned(),
                    value.clone(),
                );
                self.found.push(cell);
                Ok(())
            }
        }
    }

    /// The table of a change, once its row is known to exist, or not to, as the change needs.
    fn row(&self, table: &str, id: &str, must_exist: bool) -> Result<Table<'a>, SyncError> {
        let unknown = || SyncError::UnknownTable(table.to_owned());
        let table = self.schema.table(table).ok_or_else(unknown)?;
        if id.is_empty() {
            return Err(SyncError::EmptyChange);
        }
        let key = (table.name(), id.to_owned());
        let exists = self.created.contains(&key) || self.existing.contains(&key);
        match (exists, must_exist) {
            (true, false) => Err(SyncError::RowExists(table.name().to_owned())),
            (false, true) => Err(SyncError::RowMissing(table.name().to_owned())),
            _ => Ok(table),
        }
    }

    fn columns(
        &mut self,
        table: Table<'a>,
        id: &str,
        columns: &[(String, Value)],
    ) -> Result<(), SyncError> {
        if columns.is_empty() {
            return Err(SyncError::EmptyChange);
        }
        for (column, value) in columns {
            ensure_sendable(value)?;
            if self.schema.cell(table.name(), column).is_none() {
                return Err(SyncError::UnknownColumn {
                    table: table.name().to_owned(),
                    column: column.clone(),
                });
            }
            let cell = (
                table.name().to_owned(),
                id.to_owned(),
                column.clone(),
                value.clone(),
            );
            self.found.push(cell);
        }
        Ok(())
    }
}

/// The server writes only what every client can read back: null, a finite number, a string.
fn ensure_sendable(value: &Value) -> Result<(), SyncError> {
    match value {
        Value::Number(number) if !number.is_finite() => Err(SyncError::Value(ValueKind::NonFinite)),
        Value::Unknown(_) => Err(SyncError::Value(ValueKind::Unknown)),
        _ => Ok(()),
    }
}
