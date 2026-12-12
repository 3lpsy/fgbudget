use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::{Context, Poll};

use axum::body::{Body, Bytes};
use http_body::{Frame, SizeHint};
use tokio::sync::Notify;

use crate::Limits;

/// What one connection is doing: how many of its requests are not yet fully answered, and
/// whether it has answered one.
#[derive(Default)]
pub(crate) struct Pulse {
    open: AtomicUsize,
    is_answered: AtomicBool,
    changed: Notify,
}

impl Pulse {
    /// Counts a request as open until the returned guard is dropped.
    pub(crate) fn start(self: &Arc<Self>) -> Open {
        self.open.fetch_add(1, Ordering::SeqCst);
        self.changed.notify_one();
        Open(Arc::clone(self))
    }

    pub(crate) fn is_waiting(&self) -> bool {
        self.open.load(Ordering::SeqCst) == 0
    }

    /// Resolves once the connection has waited too long for a request: the header timeout
    /// while it has answered none, the keep-alive timeout after. Never while one is open.
    pub(crate) async fn overdue(&self, limits: &Limits) {
        loop {
            // A notification sent before this waits is kept for it, so none is missed.
            let changed = self.changed.notified();
            if !self.is_waiting() {
                changed.await;
                continue;
            }
            let limit = if self.is_answered.load(Ordering::SeqCst) {
                limits.keep_alive_timeout
            } else {
                limits.header_read_timeout
            };
            if tokio::time::timeout(limit, changed).await.is_err() {
                return;
            }
        }
    }
}

/// One open request. Its answer's body holds it, so a request is open until its last byte
/// is written or the answer is dropped.
pub(crate) struct Open(Arc<Pulse>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.is_answered.store(true, Ordering::SeqCst);
        self.0.open.fetch_sub(1, Ordering::SeqCst);
        self.0.changed.notify_one();
    }
}

/// An answer's body with its request's guard.
pub(crate) struct Answer {
    body: Body,
    _open: Open,
}

impl Answer {
    pub(crate) fn new(body: Body, open: Open) -> Self {
        Self { body, _open: open }
    }
}

impl http_body::Body for Answer {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        Pin::new(&mut self.body).poll_frame(cx)
    }

    fn is_end_stream(&self) -> bool {
        self.body.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}
