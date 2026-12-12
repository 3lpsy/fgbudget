use std::convert::Infallible;

use axum::Json;
use axum::body::Body;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use fgbudget_extractors::{Actor, BudgetScope};
use fgbudget_handlers::AppState;
use fgbudget_trace_context::in_current_context;
use fgbudget_wire::AssistantAskData;
use fgbudget_wire_meta::ApiError;
use futures_util::stream;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::turn;

const MEDIA: &str = "application/x-ndjson";
pub(crate) type Events = mpsc::Sender<Result<Value, ApiError>>;

pub(crate) async fn respond(
    state: AppState,
    actor: Actor,
    scope: BudgetScope,
    id: Option<String>,
    data: AssistantAskData,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let status = if id.is_some() {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    let streaming = headers
        .get(header::ACCEPT)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|v| v.split(',').any(|s| s.trim() == MEDIA));
    if !streaming {
        let result = turn::handle(&state, &actor, &scope, id.as_deref(), data, None).await?;
        return Ok((status, Json(result)).into_response());
    }
    let (tx, mut rx) = mpsc::channel(16);
    tokio::spawn(in_current_context(async move {
        let result = turn::handle(
            &state,
            &actor,
            &scope,
            id.as_deref(),
            data,
            Some(tx.clone()),
        )
        .await;
        let terminal = result.map(|reply| json!({"event":"done","turn":reply.data}));
        let _ = tx.send(terminal).await;
    }));
    // Preserve the ordinary HTTP error status for validation, quota and ownership failures.
    let first = rx
        .recv()
        .await
        .ok_or_else(|| ApiError::unavailable("The turn ended unexpectedly"))??;
    let frames = stream::unfold((Some(first), rx), |(first, mut rx)| async move {
        let record = match first {
            Some(value) => value,
            None => match rx.recv().await? {
                Ok(value) => value,
                Err(_) => json!({"event":"error","message":"The turn could not be completed"}),
            },
        };
        Some((Ok::<_, Infallible>(format!("{record}\n")), (None, rx)))
    });
    Ok((
        status,
        [
            (header::CONTENT_TYPE, MEDIA),
            (header::CACHE_CONTROL, "no-store, no-transform"),
            (header::HeaderName::from_static("x-accel-buffering"), "no"),
        ],
        Body::from_stream(frames),
    )
        .into_response())
}
