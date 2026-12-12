use fgbudget_actual_file::LogMessage;
use fgbudget_hlc::Timestamp;
use fgbudget_sync_values::{Value, ValueError, serialize};

/// One change: set a column of a row. `dataset` and `column` are names a peer chose, so they
/// are data until `Schema` has matched them to this budget's own tables.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub timestamp: Timestamp,
    pub dataset: String,
    pub row: String,
    pub column: String,
    pub value: Value,
}

impl Message {
    /// The value as `messages_crdt` and the wire carry it, re-encoded as upstream re-encodes a
    /// received value: `N:12abc` is logged as `N:12`.
    pub fn encoded_value(&self) -> Result<String, ValueError> {
        match &self.value {
            // A received `N:abc` is NaN; JavaScript logs it by name, and so must the log.
            Value::Number(number) if number.is_nan() => Ok("N:NaN".to_owned()),
            Value::Number(number) if number.is_infinite() => Ok(if *number > 0.0 {
                "N:Infinity".to_owned()
            } else {
                "N:-Infinity".to_owned()
            }),
            value => serialize(value),
        }
    }

    /// The row `fgbudget-actual-file` writes into a packed file's `messages_crdt`.
    pub fn to_log(&self) -> Result<LogMessage, ValueError> {
        Ok(LogMessage {
            timestamp: self.timestamp,
            dataset: self.dataset.clone(),
            row: self.row.clone(),
            column: self.column.clone(),
            value: self.encoded_value()?,
        })
    }
}
