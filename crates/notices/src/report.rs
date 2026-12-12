use chrono::Utc;
use fgbudget_orm::{DbConnection, notice};
use fgbudget_queries::{
    MAX_NOTICE_DETAIL_BYTES, MAX_NOTICE_MESSAGE_CHARS, NewNotice, QueryError, dismiss_open_notices,
    is_notice_kept, is_notice_open, report_notice,
};
use fgbudget_utils::is_denied_field;
use serde_json::{Value, json};

use crate::{Notice, Source};

/// Nesting past this is not something a person reads; it is cut instead of walked.
const MAX_DETAIL_DEPTH: usize = 6;

/// A message a person can read in one line: no control characters, bounded, never empty.
fn message_of(notice: &Notice) -> String {
    let text: String = notice
        .message
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(MAX_NOTICE_MESSAGE_CHARS)
        .collect();
    if text.trim().is_empty() {
        notice.code.to_owned()
    } else {
        text.trim().to_owned()
    }
}

/// Drops every key that names a credential, at any depth.
fn scrub(value: Value, depth: usize) -> Value {
    if depth > MAX_DETAIL_DEPTH {
        return Value::Null;
    }
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .filter(|(name, _)| !is_denied_field(name))
                .map(|(name, value)| (name, scrub(value, depth + 1)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| scrub(item, depth + 1))
                .collect(),
        ),
        other => other,
    }
}

/// The stored form of a detail: a scrubbed JSON object, or a marker when it is too large.
fn detail_of(detail: Option<Value>) -> Option<String> {
    let scrubbed = match scrub(detail?, 0) {
        object @ Value::Object(_) => object,
        other => json!({ "value": other }),
    };
    let text = scrubbed.to_string();
    if text.len() > MAX_NOTICE_DETAIL_BYTES {
        Some(json!({ "truncated": true }).to_string())
    } else {
        Some(text)
    }
}

/// Stores a notice, or updates the open one about the same thing, and returns its row.
pub async fn try_report(db: &DbConnection, notice: Notice) -> Result<notice::Model, QueryError> {
    let new = NewNotice {
        severity: notice.severity.as_str().to_owned(),
        source: notice.source.as_str().to_owned(),
        code: notice.code.to_owned(),
        message: message_of(&notice),
        file_id: notice.file_id,
        detail: detail_of(notice.detail),
    };
    report_notice(db, new, Utc::now()).await
}

/// Tells people about something that went wrong. It never fails its caller: the work that
/// reports is already in trouble, and a notice that cannot be stored is logged instead.
pub async fn report(db: &DbConnection, notice: Notice) {
    let (source, code) = (notice.source.as_str(), notice.code);
    if let Err(error) = try_report(db, notice).await {
        tracing::error!(source, code, %error, "a notice could not be stored");
    }
}

/// Takes a standing notice out of the feed once what it says is no longer so, for the budget
/// it was about. Like `report` it never fails its caller.
pub async fn resolve(db: &DbConnection, source: Source, code: &'static str, file: Option<&str>) {
    let source = source.as_str();
    if let Err(error) = dismiss_open_notices(db, source, code, file, Utc::now()).await {
        tracing::error!(source, code, %error, "a notice could not be resolved");
    }
}

/// Whether a notice about this was ever filed and is still kept, dismissed or not: what a
/// caller that tells people once asks before filing. A feed that cannot be read answers yes,
/// so nothing is filed twice.
pub async fn is_filed(
    db: &DbConnection,
    source: Source,
    code: &'static str,
    file: Option<&str>,
) -> bool {
    let source = source.as_str();
    match is_notice_kept(db, source, code, file).await {
        Ok(is_kept) => is_kept,
        Err(error) => {
            tracing::error!(source, code, %error, "the notices feed could not be read");
            true
        }
    }
}

/// Whether a standing notice about this is still in the feed. A feed that cannot be read
/// answers no: the caller files, and `report` coalesces.
pub async fn is_standing(
    db: &DbConnection,
    source: Source,
    code: &'static str,
    file: Option<&str>,
) -> bool {
    let source = source.as_str();
    match is_notice_open(db, source, code, file).await {
        Ok(is_open) => is_open,
        Err(error) => {
            tracing::error!(source, code, %error, "the notices feed could not be read");
            false
        }
    }
}
