use std::future::Future;
use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;

use axum::Router;
use axum::serve::Listener;
use tokio::sync::{Semaphore, watch};

use crate::Limits;
use crate::connection::serve_connection;

/// Serves `router` on `listener` within `limits` until `stop` resolves, then stops accepting
/// and returns once every open request is answered. Each request carries its peer's address
/// as `ConnectInfo<SocketAddr>`.
pub async fn serve<L>(
    mut listener: L,
    router: Router,
    limits: Limits,
    stop: impl Future<Output = ()>,
) where
    L: Listener<Addr = SocketAddr>,
{
    let most = limits.max_connections.max(1);
    let places = Arc::new(Semaphore::new(most as usize));
    let (stopping, stopped) = watch::channel(false);
    let mut stop = pin!(stop);
    loop {
        // A place first, so a connection past the cap waits in the kernel's queue.
        let place = tokio::select! {
            place = Arc::clone(&places).acquire_owned() => place,
            () = stop.as_mut() => break,
        };
        let Ok(place) = place else { break };
        let (io, peer) = tokio::select! {
            accepted = listener.accept() => accepted,
            () = stop.as_mut() => break,
        };
        let router = router.clone();
        let stopped = stopped.clone();
        tokio::spawn(serve_connection(io, peer, router, limits, stopped, place));
    }
    drop(listener);
    // Every receiver may be gone already; then nobody needs telling.
    let _ = stopping.send(true);
    // Each connection gives its place back as it closes, so all of them back means all closed.
    let _closed = places.acquire_many(most).await;
}
