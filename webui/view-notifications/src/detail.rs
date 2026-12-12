use fgbudget_webui_model::{Notice, ago};
use serde_json::Value;

use crate::words::{humanized, until};

/// The label of a detail's field, for the ones the server is known to send.
fn label_of(name: &str) -> String {
    match name {
        "retry_at" => "Next try".to_owned(),
        "connection_id" => "Connection".to_owned(),
        "transactions_unanswered" => "Transactions without an answer".to_owned(),
        "transactions_unusable" => "Transactions with an unusable answer".to_owned(),
        "transactions_truncated" => "Transactions the model ran out of tokens on".to_owned(),
        "transactions_skipped" => "Transactions not asked about this run".to_owned(),
        "refused" => "Refused today".to_owned(),
        "broken" => "Problems".to_owned(),
        "problems" => "Problem".to_owned(),
        "truncated" => "Cut short".to_owned(),
        other => humanized(other),
    }
}

/// One value as plain text: a string without its quotes, a list or an object as its parts.
fn plain(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "Yes".to_owned(),
        Value::Bool(false) => "No".to_owned(),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Array(items) => items.iter().map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| format!("{}: {}", humanized(name), plain(value)))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// A Unix time the server sent, as how far away it is.
fn moment(now: i64, value: &Value) -> Option<String> {
    let at = value.as_i64()?;
    Some(if at > now {
        until(now, at)
    } else {
        ago(now, at)
    })
}

/// What else is known, as label and value lines: the detail's fields (a list as one line per
/// item), when it was first seen, the server's own sentence if the page replaced it, and the
/// code. Nothing of the detail for one that is not an object.
pub(crate) fn detail_lines(notice: &Notice, now: i64, is_reworded: bool) -> Vec<(String, String)> {
    let mut lines = Vec::new();
    if let Some(Value::Object(fields)) = notice.detail.as_ref() {
        for (name, value) in fields {
            let label = label_of(name);
            match value {
                Value::Array(items) if items.iter().any(Value::is_object) => {
                    for (index, item) in items.iter().enumerate() {
                        lines.push((format!("{label} {}", index + 1), plain(item)));
                    }
                }
                at if name.ends_with("_at") => {
                    lines.push((label, moment(now, at).unwrap_or_else(|| plain(at))));
                }
                other => lines.push((label, plain(other))),
            }
        }
    }
    lines.push(("First seen".to_owned(), ago(now, notice.first_seen_at)));
    if is_reworded {
        lines.push(("The server's words".to_owned(), notice.message.clone()));
    }
    lines.push(("Code".to_owned(), notice.code.clone()));
    lines
}
