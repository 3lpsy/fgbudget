use fgbudget_sync_core::Change;
use fgbudget_sync_values::Value;

pub(crate) type Columns = Vec<(&'static str, Value)>;

fn owned(columns: Columns) -> Vec<(String, Value)> {
    columns
        .into_iter()
        .map(|(column, value)| (column.to_owned(), value))
        .collect()
}

pub(crate) fn insert(table: &str, id: &str, columns: Columns) -> Change {
    Change::Insert {
        table: table.to_owned(),
        id: id.to_owned(),
        columns: owned(columns),
    }
}

pub(crate) fn update(table: &str, id: &str, columns: Columns) -> Change {
    Change::Update {
        table: table.to_owned(),
        id: id.to_owned(),
        columns: owned(columns),
    }
}

pub(crate) fn tombstone(table: &str, id: &str) -> Change {
    Change::Tombstone {
        table: table.to_owned(),
        id: id.to_owned(),
    }
}

// Amounts are capped at 2^51 by validation, so the conversion is exact.
pub(crate) fn int(value: i64) -> Value {
    Value::Number(value as f64)
}

pub(crate) fn number(value: f64) -> Value {
    Value::Number(value)
}

pub(crate) fn flag(value: bool) -> Value {
    int(i64::from(value))
}

pub(crate) fn text(value: impl Into<String>) -> Value {
    Value::String(value.into())
}

pub(crate) fn opt_text(value: Option<&str>) -> Value {
    value.map_or(Value::Null, text)
}
