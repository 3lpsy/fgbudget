use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderName, StatusCode};
use axum::response::{IntoResponse, Response};
use fgbudget_extractors::{Actor, ActualError};
use fgbudget_handlers::AppState;
use fgbudget_orm::{begin_write, file};
use fgbudget_queries::{
    LogEntry, QueryError, append_sync_messages, sync_messages_after, sync_snapshot,
};
use fgbudget_sync_core::{Message, SyncError};
use fgbudget_sync_proto::{MessageEnvelope, SyncRequest, SyncResponse, decode, encode};
use fgbudget_utils::error_chain;

use super::absorbed::keep_absorbed_gone;
use super::file::{ensure_reader, existing, locked, now_ms, reading};
use super::headers::is_content_type;
use super::refusal::{SyncRefusal, no_encryption, query, text, too_large};

const SYNC_TYPE: &str = "application/actual-sync";
/// Upstream names its one sync implementation in every answer.
const SYNC_METHOD: &str = "x-actual-sync-method";
/// The sync format clients are on; a file uploaded in an older one is refused.
const SYNC_FORMAT_VERSION: i16 = 2;

/// Upstream's answer to a body it cannot read as a `SyncRequest`.
fn unreadable() -> SyncRefusal {
    ActualError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal-error").into()
}

/// Upstream's `validateSyncedFile`, first match first, and the file's group. No file here has
/// a key, so `file-key-mismatch` cannot arise and any key id in a request is a new key.
fn ensure_syncable<'a>(
    file: &'a file::Model,
    request: &SyncRequest,
) -> Result<&'a str, SyncRefusal> {
    if file
        .sync_version
        .is_none_or(|version| version < SYNC_FORMAT_VERSION)
    {
        return Err(text("file-old-version"));
    }
    let Some(group_id) = file.group_id.as_deref() else {
        return Err(text("file-needs-upload"));
    };
    if request.group_id != group_id {
        return Err(text("file-has-reset"));
    }
    if !request.key_id.is_empty() {
        return Err(text("file-has-new-key"));
    }
    Ok(group_id)
}

/// The batch decoded, or the refusal of the first message the server cannot read. Nothing of
/// a refused batch is stored: the live copy must be able to apply whatever the log holds.
fn readable(envelopes: &[MessageEnvelope]) -> Result<Vec<Message>, SyncRefusal> {
    let mut messages = Vec::with_capacity(envelopes.len());
    for envelope in envelopes {
        match Message::from_envelope(envelope) {
            Ok(message) => messages.push(message),
            Err(SyncError::Encrypted) => return Err(no_encryption()),
            // Upstream fails the same way on a timestamp it cannot parse.
            Err(SyncError::Timestamp(_)) => return Err(unreadable()),
            Err(_) => return Err(text("invalid-message")),
        }
    }
    Ok(messages)
}

/// `POST /sync/sync`: stores the client's messages in the file's group log and answers with
/// the messages later than `since` and the group's merkle trie. The log is what clients sync
/// from; the server's live copy applies the same batch afterwards, and a copy that falls
/// behind is caught up from the log when it is next opened.
pub async fn post(
    State(state): State<AppState>,
    actor: Actor,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<Response, SyncRefusal> {
    let body = body.map_err(|_| too_large())?;
    if !is_content_type(&headers, SYNC_TYPE) {
        return Err(unreadable());
    }
    let request: SyncRequest = decode(&body).map_err(|_| unreadable())?;
    if request.since.is_empty() {
        let status = StatusCode::UNPROCESSABLE_ENTITY;
        let required = ActualError::new(status, "unprocessable-entity");
        return Err(required.with_details("since-required").into());
    }
    let missing = || text("file-not-found");
    let file_id = Some(request.file_id.as_str()).filter(|id| !id.is_empty());
    let file = existing(&state, file_id, missing()).await?;
    ensure_reader(&state, &actor, &file).await?;
    if request.messages.is_empty() {
        let (lease, file) = reading(&state, &file, missing()).await?;
        let group = ensure_syncable(&file, &request)?;
        if lease.is_current_shared(&file)
            && let Some((newer, merkle)) = sync_snapshot(&state.db, group, &request.since)
                .await
                .map_err(query)?
        {
            drop(lease);
            return Ok(response(newer, merkle));
        }
    }
    // A reset or deletion can win while switching leases, so validate the new row again.
    let (mut lease, file) = locked(&state, &file, missing()).await?;
    let group_id = ensure_syncable(&file, &request)?;
    let messages = readable(&request.messages)?;
    let entries: Vec<LogEntry> = request.messages.iter().map(entry).collect();

    let db_error = |error| query(QueryError::from(error));
    // A client that hangs up during the commit drops this request before the apply below.
    if !entries.is_empty() {
        lease.log_will_change().await;
    }
    let txn = begin_write(&state.db).await.map_err(db_error)?;
    // Read before the insert, as upstream: a client's own new messages never come back.
    let newer = sync_messages_after(&txn, group_id, &request.since).await;
    let newer = newer.map_err(query)?;
    let appended = append_sync_messages(&txn, group_id, &entries).await;
    let appended = appended.map_err(query)?;
    txn.commit().await.map_err(db_error)?;

    let applied = if messages.is_empty() {
        // A cancelled push can leave an open copy behind even when this client sends nothing.
        lease.budget(&file, now_ms()).await.map(|_| ())
    } else {
        lease.apply(&file, &messages, now_ms()).await.map(|_| ())
    };
    if let Err(error) = applied {
        let error = error_chain(&error);
        tracing::error!(budget_id = %file.id, %error, "the live copy is behind the group log");
    }
    keep_absorbed_gone(&state, &mut lease, &file, &messages).await;
    drop(lease);
    Ok(response(newer, appended.merkle))
}

fn response(newer: Vec<fgbudget_orm::sync_message::Model>, merkle: String) -> Response {
    let response = SyncResponse {
        messages: newer.into_iter().map(envelope).collect(),
        merkle,
    };
    let method = HeaderName::from_static(SYNC_METHOD);
    let headers = [(CONTENT_TYPE, SYNC_TYPE), (method, "simple")];
    (headers, encode(&response)).into_response()
}

/// The bytes are logged as sent: other clients receive exactly what this one wrote.
fn entry(envelope: &MessageEnvelope) -> LogEntry {
    LogEntry {
        timestamp: envelope.timestamp.clone(),
        content: envelope.content.clone(),
    }
}

fn envelope(row: fgbudget_orm::sync_message::Model) -> MessageEnvelope {
    MessageEnvelope {
        timestamp: row.timestamp,
        is_encrypted: row.is_encrypted,
        content: row.content,
    }
}
