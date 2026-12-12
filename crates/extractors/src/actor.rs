use std::ops::Deref;

use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;

use crate::ActualError;

/// The authenticated user of a request: what `identify` put on it. A handler that takes an
/// `Actor` cannot be reached without authentication, and never by a read-only key if it writes.
#[derive(Debug, Clone)]
pub struct Actor(pub fgbudget_auth::Actor);

impl Deref for Actor {
    type Target = fgbudget_auth::Actor;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Actor {
    type Rejection = ActualError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        // A route registered as public has no actor to give: a bug, answered closed.
        parts
            .extensions
            .get::<fgbudget_auth::Actor>()
            .cloned()
            .map(Self)
            .ok_or_else(|| {
                tracing::error!("a handler asked for the actor of a public route");
                ActualError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal-error")
            })
    }
}
