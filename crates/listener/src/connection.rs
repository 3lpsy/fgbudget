use std::convert::Infallible;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{OwnedSemaphorePermit, watch};
use tower::ServiceExt;

use crate::Limits;
use crate::pulse::{Answer, Pulse};

/// Serves one connection until its client closes it, keeps the server waiting too long for a
/// request, or the server stops. `_place` is its share of the connection cap.
pub(crate) async fn serve_connection<I>(
    io: I,
    peer: SocketAddr,
    router: Router,
    limits: Limits,
    mut stopping: watch::Receiver<bool>,
    _place: OwnedSemaphorePermit,
) where
    I: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let pulse = Arc::new(Pulse::default());
    let service = {
        let pulse = Arc::clone(&pulse);
        service_fn(move |mut request: Request<Incoming>| {
            let open = pulse.start();
            // The sign-in and API key limits count clients by it.
            request.extensions_mut().insert(ConnectInfo(peer));
            let router = router.clone();
            async move {
                let response = router.oneshot(request.map(Body::new)).await?;
                Ok::<_, Infallible>(response.map(|body| Answer::new(body, open)))
            }
        })
    };
    let connection = http1::Builder::new().serve_connection(TokioIo::new(io), service);
    let mut connection = pin!(connection);
    let mut is_stopping = false;
    loop {
        tokio::select! {
            served = connection.as_mut() => {
                if let Err(error) = served {
                    tracing::debug!(%error, "a connection ended with an error");
                }
                return;
            }
            // Dropping the connection closes it: no request is open to finish.
            () = pulse.overdue(&limits) => return,
            _ = stopping.changed(), if !is_stopping => {
                is_stopping = true;
                if pulse.is_waiting() {
                    return;
                }
                // The open request is answered, then the connection closes.
                connection.as_mut().graceful_shutdown();
            }
        }
    }
}
