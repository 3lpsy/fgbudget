use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::header::CONTENT_TYPE;
use opentelemetry::KeyValue;
use opentelemetry::trace::Status;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::trace::{Sampler, SdkTracerProvider, SpanData, SpanExporter};
use tower::ServiceExt;

#[derive(Clone, Debug)]
struct Capture(Arc<Mutex<Vec<SpanData>>>);

impl SpanExporter for Capture {
    async fn export(&self, spans: Vec<SpanData>) -> OTelSdkResult {
        self.0.lock().unwrap().extend(spans);
        Ok(())
    }
}

// The tracer provider is global to the process: tests that install one take turns.
static PROVIDER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const TRACE: &str = "4bf92f3577b34da6a3ce929d0e0e4736";
const PARENT: &str = "00f067aa0ba902b7";

fn installed(sampler: Sampler) -> (SdkTracerProvider, Arc<Mutex<Vec<SpanData>>>) {
    let captured = Arc::new(Mutex::new(Vec::new()));
    let provider = SdkTracerProvider::builder()
        .with_sampler(sampler)
        .with_simple_exporter(Capture(captured.clone()))
        .build();
    opentelemetry::global::set_tracer_provider(provider.clone());
    (provider, captured)
}

fn traced(router: axum::Router) -> axum::Router {
    router.layer(axum::middleware::from_fn_with_state(
        true,
        super::trace_request,
    ))
}

/// Sends a sampled `traceparent` from `peer`, when one is given, and says which trace the
/// answer belongs to.
async fn answered_trace(app: &axum::Router, peer: Option<[u8; 4]>) -> String {
    let mut request = axum::http::Request::get("/probe")
        .header("traceparent", format!("00-{TRACE}-{PARENT}-01"))
        .body(Body::empty())
        .unwrap();
    if let Some(peer) = peer {
        let peer = SocketAddr::from((peer, 40_000));
        request.extensions_mut().insert(ConnectInfo(peer));
    }
    let response = app.clone().oneshot(request).await.unwrap();
    let parent = response.headers()["traceparent"].to_str().unwrap();
    parent.split('-').nth(1).unwrap().to_owned()
}

#[tokio::test]
async fn only_the_loopback_front_continues_a_trace_and_no_caller_forces_sampling() {
    let _turn = PROVIDER.lock().await;
    // Unsampled unless a parent says otherwise: a parent that got through would force it.
    let (provider, captured) = installed(Sampler::ParentBased(Box::new(Sampler::AlwaysOff)));
    let app = traced(axum::Router::new().route("/probe", axum::routing::get(|| async {})));

    // A browser or client on the network, and a request with no known peer, start a root.
    assert_ne!(answered_trace(&app, Some([192, 0, 2, 10])).await, TRACE);
    assert_ne!(answered_trace(&app, None).await, TRACE);
    provider.force_flush().unwrap();
    assert!(
        captured.lock().unwrap().is_empty(),
        "a caller forced sampling"
    );

    assert_eq!(answered_trace(&app, Some([127, 0, 0, 1])).await, TRACE);
    provider.force_flush().unwrap();
    let spans = captured.lock().unwrap().clone();
    let [span] = spans.as_slice() else {
        panic!("expected the relayed request's span, got {spans:?}");
    };
    assert_eq!(span.span_context.trace_id().to_string(), TRACE);
    assert_eq!(span.parent_span_id.to_string(), PARENT);
    provider.shutdown().unwrap();
}

#[tokio::test]
async fn an_event_stream_span_ends_with_its_head_and_a_closed_tab_is_no_error() {
    let _turn = PROVIDER.lock().await;
    let (provider, captured) = installed(Sampler::AlwaysOn);
    let endless = || async {
        let body = Body::from_stream(futures_util::stream::pending::<Result<Bytes, Infallible>>());
        ([(CONTENT_TYPE, "text/event-stream")], body)
    };
    let app = traced(axum::Router::new().route("/events", axum::routing::get(endless)));
    let request = axum::http::Request::get("/events")
        .body(Body::empty())
        .unwrap();
    let stream = app.oneshot(request).await.unwrap();
    assert!(stream.headers().contains_key("traceparent"));
    // The tab closes the open stream.
    drop(stream);
    provider.force_flush().unwrap();
    let spans = captured.lock().unwrap().clone();
    let [span] = spans.as_slice() else {
        panic!("the stream is one span: {spans:?}");
    };
    assert!(
        span.attributes
            .contains(&KeyValue::new("http.route", "/events"))
    );
    assert_eq!(span.status, Status::Unset);
    provider.shutdown().unwrap();
}
