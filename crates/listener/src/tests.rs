use std::net::SocketAddr;
use std::time::Duration;

use axum::Router;
use axum::extract::ConnectInfo;
use axum::routing::get;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::{Limits, serve};

const LONG: Duration = Duration::from_secs(30);
/// Far past every timeout a test sets, so only a missing limit runs into it.
const PATIENCE: Duration = Duration::from_secs(3);
const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: test\r\n\r\n";

fn limits(header: Duration, keep_alive: Duration, max_connections: u32) -> Limits {
    Limits {
        header_read_timeout: header,
        keep_alive_timeout: keep_alive,
        max_connections,
    }
}

struct Served {
    address: SocketAddr,
    stop: oneshot::Sender<()>,
    task: JoinHandle<()>,
}

async fn served(limits: Limits) -> Served {
    let router = Router::new()
        .route("/", get(|| async { "ok" }))
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(600)).await;
                "slow"
            }),
        )
        .route(
            "/peer",
            get(|ConnectInfo(peer): ConnectInfo<SocketAddr>| async move { peer.to_string() }),
        );
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let stopped = async {
        let _ = stopped.await;
    };
    let task = tokio::spawn(serve(listener, router, limits, stopped));
    Served {
        address,
        stop,
        task,
    }
}

/// Reads one answer whose body is short: the head, then what `Content-Length` says.
async fn answer(stream: &mut TcpStream) -> String {
    let mut read = Vec::new();
    let mut buffer = [0u8; 1024];
    loop {
        let text = String::from_utf8_lossy(&read).to_string();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            if body.len() >= length {
                return body.to_owned();
            }
        }
        let count = tokio::time::timeout(PATIENCE, stream.read(&mut buffer))
            .await
            .expect("an answer in time")
            .unwrap();
        assert!(count > 0, "closed before the answer");
        read.extend_from_slice(&buffer[..count]);
    }
}

/// Whether the server closes the connection within `within`.
async fn is_closed_within(stream: &mut TcpStream, within: Duration) -> bool {
    let mut buffer = [0u8; 64];
    match tokio::time::timeout(within, stream.read(&mut buffer)).await {
        Ok(Ok(0) | Err(_)) => true,
        Ok(Ok(_)) | Err(_) => false,
    }
}

#[tokio::test]
async fn a_connection_that_sends_nothing_is_closed_at_the_header_timeout() {
    let served = served(limits(Duration::from_millis(200), LONG, 8)).await;
    let mut stream = TcpStream::connect(served.address).await.unwrap();
    assert!(is_closed_within(&mut stream, PATIENCE).await);
}

#[tokio::test]
async fn headers_sent_a_byte_at_a_time_are_cut_at_the_header_timeout() {
    let served = served(limits(Duration::from_millis(300), LONG, 8)).await;
    let stream = TcpStream::connect(served.address).await.unwrap();
    let (mut reading, mut writing) = stream.into_split();
    let trickle = tokio::spawn(async move {
        let mut sent = writing.write_all(b"GET / HTTP/1.1\r\n").await;
        while sent.is_ok() {
            tokio::time::sleep(Duration::from_millis(50)).await;
            sent = writing.write_all(b"X").await;
        }
    });
    let mut buffer = [0u8; 64];
    let read = tokio::time::timeout(PATIENCE, reading.read(&mut buffer)).await;
    assert!(matches!(read, Ok(Ok(0) | Err(_))), "still open: {read:?}");
    trickle.abort();
}

#[tokio::test]
async fn an_answered_connection_is_closed_once_idle_for_the_keep_alive_timeout() {
    // The header timeout is long, so only the keep-alive one can close it in time.
    let served = served(limits(LONG, Duration::from_millis(200), 8)).await;
    let mut stream = TcpStream::connect(served.address).await.unwrap();
    stream.write_all(GET).await.unwrap();
    assert_eq!(answer(&mut stream).await, "ok");
    assert!(is_closed_within(&mut stream, PATIENCE).await);
}

#[tokio::test]
async fn a_request_slower_than_both_timeouts_is_answered_and_the_connection_kept() {
    let short = Duration::from_millis(200);
    let served = served(limits(short, short, 8)).await;
    let mut stream = TcpStream::connect(served.address).await.unwrap();
    stream
        .write_all(b"GET /slow HTTP/1.1\r\nHost: test\r\n\r\n")
        .await
        .unwrap();
    assert_eq!(answer(&mut stream).await, "slow");
    stream.write_all(GET).await.unwrap();
    assert_eq!(answer(&mut stream).await, "ok");
}

#[tokio::test]
async fn a_connection_past_the_cap_waits_until_one_closes() {
    let served = served(limits(LONG, LONG, 1)).await;
    // The first holds the only place once accepted; an answer on it proves it was.
    let mut first = TcpStream::connect(served.address).await.unwrap();
    first.write_all(GET).await.unwrap();
    assert_eq!(answer(&mut first).await, "ok");
    let mut second = TcpStream::connect(served.address).await.unwrap();
    second.write_all(GET).await.unwrap();
    let mut buffer = [0u8; 64];
    let early = tokio::time::timeout(Duration::from_millis(300), second.read(&mut buffer)).await;
    assert!(early.is_err(), "answered past the cap: {early:?}");
    drop(first);
    assert_eq!(answer(&mut second).await, "ok");
}

#[tokio::test]
async fn stopping_answers_the_open_request_and_closes_waiting_connections() {
    let served = served(limits(LONG, LONG, 8)).await;
    let mut waiting = TcpStream::connect(served.address).await.unwrap();
    waiting.write_all(GET).await.unwrap();
    assert_eq!(answer(&mut waiting).await, "ok");
    let mut busy = TcpStream::connect(served.address).await.unwrap();
    busy.write_all(b"GET /slow HTTP/1.1\r\nHost: test\r\n\r\n")
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    served.stop.send(()).unwrap();
    assert!(is_closed_within(&mut waiting, Duration::from_millis(500)).await);
    assert_eq!(answer(&mut busy).await, "slow");
    assert!(is_closed_within(&mut busy, PATIENCE).await);
    tokio::time::timeout(PATIENCE, served.task)
        .await
        .expect("serve returns once drained")
        .unwrap();
}

#[tokio::test]
async fn each_request_carries_the_address_of_its_peer() {
    let served = served(limits(LONG, LONG, 8)).await;
    let mut stream = TcpStream::connect(served.address).await.unwrap();
    let local = stream.local_addr().unwrap();
    stream
        .write_all(b"GET /peer HTTP/1.1\r\nHost: test\r\n\r\n")
        .await
        .unwrap();
    assert_eq!(answer(&mut stream).await, local.to_string());
}
