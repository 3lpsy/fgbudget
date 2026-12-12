use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::SET_COOKIE;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use fgbudget_extractors::{Access, Authenticator, Refused, SessionCookie, identify};

/// What the guard of one route knows: who can tell the caller, and what the route does.
#[derive(Clone)]
pub(crate) struct Guard {
    pub authenticator: Arc<Authenticator>,
    pub access: Access,
    /// The largest JSON body read to look for a token in it.
    pub max_body_bytes: usize,
    /// The web UI's session cookie, which only fgbudget's own API reads, and the server's origin.
    pub cookie: Arc<SessionCookie>,
}

/// Lets a request through to an Actual route only with an actor on it. A refusal is worded as
/// upstream words it, so a client reacts as it would to upstream. No cookie is read here:
/// an Actual client names its token in every request.
pub(crate) async fn actual(State(guard): State<Guard>, request: Request, next: Next) -> Response {
    match admit(&guard, None, request).await {
        Ok(request) => next.run(request).await,
        Err(refused) => refused.refusal.into_actual().into_response(),
    }
}

/// The same for a route of fgbudget's own API, refusing in its envelope. Here the web UI's
/// session cookie also names the caller, and a refusal of a stale one takes it back.
pub(crate) async fn api(State(guard): State<Guard>, request: Request, next: Next) -> Response {
    match admit(&guard, Some(guard.cookie.as_ref()), request).await {
        Ok(request) => next.run(request).await,
        Err(refused) => {
            let mut response = refused.refusal.into_api().into_response();
            if refused.is_stale_cookie {
                let headers = response.headers_mut();
                headers.append(SET_COOKIE, guard.cookie.clear());
            }
            response
        }
    }
}

pub(crate) async fn mcp(
    State(state): State<fgbudget_handlers::AppState>,
    request: Request,
    next: Next,
) -> Response {
    match fgbudget_mcp::authenticate(&state, request).await {
        Ok(request) => next.run(noted(request)).await,
        Err(response) => *response,
    }
}

/// Identifies the caller and names them on the request's span, for every line logged below.
async fn admit(
    guard: &Guard,
    cookie: Option<&SessionCookie>,
    request: Request,
) -> Result<Request, Refused> {
    let request = identify(
        &guard.authenticator,
        guard.access,
        guard.max_body_bytes,
        cookie,
        request,
    )
    .await?;
    Ok(noted(request))
}

// Names the actor on the request's span, for every line logged below.
fn noted(request: Request) -> Request {
    if let Some(actor) = request.extensions().get::<fgbudget_auth::Actor>() {
        fgbudget_trace_context::note_actor(&actor.user_id);
        tracing::Span::current().record("read_only", actor.is_read_only());
    }
    request
}
