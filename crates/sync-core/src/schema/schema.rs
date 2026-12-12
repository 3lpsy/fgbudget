use std::collections::HashMap;

use sea_orm::{ConnectionTrait, DbErr};

use super::cell::{Cell, Table};
use crate::sql;

/// Tables that hold sync's own state or the client's bookkeeping. A message naming one is
/// deferred like unknown schema; upstream would write it.
const RESERVED_PREFIXES: [&str; 4] = ["sqlite_", "messages_", "__", "kvcache"];

/// The tables and columns of one budget database that a message may name, read once from the
/// database itself. Load it again after a migration.
#[derive(Debug, Clone, Default)]
pub struct Schema {
    // Keyed in ASCII lower case, as SQLite matches identifiers.
    tables: HashMap<String, Columns>,
}

#[derive(Debug, Clone, Default)]
struct Columns {
    table: String,
    columns: HashMap<String, String>,
}

impl Schema {
    pub async fn load<C: ConnectionTrait>(db: &C) -> Result<Self, DbErr> {
        let mut tables: HashMap<String, Columns> = HashMap::new();
        for (table, column) in sql::table_columns(db).await? {
            let entry = tables.entry(table.to_ascii_lowercase()).or_default();
            entry.columns.insert(column.to_ascii_lowercase(), column);
            entry.table = table;
        }
        // A row is addressed by `id`; a table without one cannot take a message.
        tables.retain(|key, columns| {
            columns.columns.contains_key("id")
                && !RESERVED_PREFIXES
                    .iter()
                    .any(|prefix| key.starts_with(prefix))
        });
        Ok(Self { tables })
    }

    pub(crate) fn table(&self, dataset: &str) -> Option<Table<'_>> {
        self.columns(dataset)
            .map(|columns| Table::new(&columns.table))
    }

    /// The cell a message names, if this budget has it. `id` is the row's address, not a cell.
    pub(crate) fn cell(&self, dataset: &str, column: &str) -> Option<Cell<'_>> {
        let columns = self.columns(dataset)?;
        let key = column.to_ascii_lowercase();
        if key == "id" {
            return None;
        }
        let name = columns.columns.get(&key)?;
        Some(Cell::new(Table::new(&columns.table), name))
    }

    fn columns(&self, dataset: &str) -> Option<&Columns> {
        self.tables.get(&dataset.to_ascii_lowercase())
    }
}
