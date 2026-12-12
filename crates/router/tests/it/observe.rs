use std::net::SocketAddr;
use std::sync::Arc;

use crate::support::api::{HOME, household};
use crate::support::{TestApp, ada};
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use fgbudget_handlers::Observe;
use fgbudget_logging::{Level, LogBuffer, LogEntry, LogQuery};
use tower::ServiceExt;

const REQUEST_ID: &str = "x-request-id";
const PARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

fn buffer() -> Arc<LogBuffer> {
    Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024))
}

fn everything(buffer: &LogBuffer) -> Vec<LogEntry> {
    buffer.search(&LogQuery::default(), 0, 10_000).0
}

/// One GET as the front on loopback sends it, or as a stranger does.
async fn get_from(app: &TestApp, peer: [u8; 4], id: Option<&str>) -> HeaderMap {
    let router = fgbudget_router::router(app.state.clone())
        .layer(MockConnectInfo(SocketAddr::from((peer, 40000))));
    let mut request = Request::get("/info").header("traceparent", PARENT);
    if let Some(id) = id {
        request = request.header(REQUEST_ID, id);
    }
    let response = router
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    response.headers().clone()
}

fn is_generated(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[tokio::test]
async fn request_id_is_generated_returned_and_on_every_line_of_the_request() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let logged = buffer();
    let _capture = fgbudget_logging::capture(logged.clone());

    let reply = app.api(Method::GET, "/accounts", Some(&token), None).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let id = reply.headers[REQUEST_ID].to_str().unwrap().to_owned();
    assert!(is_generated(&id), "{id}");

    let lines: Vec<LogEntry> = everything(&logged)
        .into_iter()
        .filter(|line| line.fields.get("request_id").and_then(|v| v.as_str()) == Some(&id))
        .collect();
    let answered = lines.iter().find(|line| line.message == "request");
    let answered = answered.expect("request id propagation: the request line carries the id");
    assert_eq!(answered.fields["route"], "/api/v1/accounts");
    assert_eq!(answered.fields["method"], "GET");
    assert_eq!(answered.fields["status"], 200);
    assert_eq!(answered.fields["budget_id"], HOME);
    assert_eq!(answered.fields["user_id"], app.user_id(&token).await);
    // Every line logged while it was answered names the request, and none names another.
    let inside = everything(&logged)
        .into_iter()
        .filter(|line| {
            line.fields.get("route").and_then(|v| v.as_str()) == Some("/api/v1/accounts")
        })
        .count();
    assert_eq!(inside, lines.len());
}

#[tokio::test]
async fn request_id_of_the_front_is_kept_and_a_strangers_is_not() {
    let app = TestApp::new().await;
    // The front on loopback names the request; its id comes back as sent.
    let headers = get_from(&app, [127, 0, 0, 1], Some("front-7f3a.1")).await;
    assert_eq!(headers[REQUEST_ID], "front-7f3a.1");
    // An id that is not one is replaced, even from the front.
    for bad in ["has space", "semi;colon", &"a".repeat(65)] {
        let headers = get_from(&app, [127, 0, 0, 1], Some(bad)).await;
        assert!(is_generated(headers[REQUEST_ID].to_str().unwrap()), "{bad}");
    }
    // Anyone else cannot plant an id in the log.
    let headers = get_from(&app, [192, 0, 2, 10], Some("planted")).await;
    assert!(is_generated(headers[REQUEST_ID].to_str().unwrap()));
    // Trace export is off: no trace is continued and no parent is answered.
    assert!(!headers.contains_key("traceparent"));
    let headers = get_from(&app, [127, 0, 0, 1], None).await;
    assert!(!headers.contains_key("traceparent"));
}

#[tokio::test]
async fn span_fields_never_contain_a_token_or_a_key() {
    let app = TestApp::new().await;
    let logged = buffer();
    let _capture = fgbudget_logging::capture(logged.clone());
    // Signing in, minting a key and using both all happen under the capture.
    let token = household(&app).await;
    let key = app.key(&token, false).await;
    for credential in [token.as_str(), key.as_str()] {
        for path in ["/accounts", "/session", "/budgets", "/no-such-route"] {
            app.api(Method::GET, path, Some(credential), None).await;
        }
        let path = format!("/accounts?budget={HOME}");
        app.api(Method::GET, &path, Some(credential), None).await;
        app.get("/account/validate", Some(credential)).await;
        // A credential where none belongs: in the address.
        let stray = format!("/api/v1/session?token={credential}");
        let request = Request::get(stray).header(AUTHORIZATION, format!("Bearer {credential}"));
        app.send(request.body(Body::empty()).unwrap()).await;
    }
    app.api(
        Method::GET,
        "/session",
        Some("fgb_not-a-real-key-000000"),
        None,
    )
    .await;
    app.api(Method::POST, "/sign-out", Some(&token), None).await;

    let lines = everything(&logged);
    assert!(lines.len() > 10, "only {} lines were captured", lines.len());
    assert!(lines.iter().any(|line| line.fields.contains_key("user_id")));
    for line in &lines {
        let text = format!(
            "{} {} {}",
            line.target,
            line.message,
            serde_json::to_string(&line.fields).unwrap()
        );
        assert!(!text.contains(&token), "a session token was logged: {text}");
        assert!(!text.contains(&key), "an API key was logged: {text}");
        assert!(
            !text.contains("not-a-real-key"),
            "a refused key was logged: {text}"
        );
        assert!(
            !text.contains("?token="),
            "a query string was logged: {text}"
        );
        for name in line.fields.keys() {
            assert!(!fgbudget_logging::is_denied_field(name), "{name} was kept");
        }
    }
}

#[tokio::test]
async fn slow_requests_are_warned_about_above_the_threshold_only() {
    let mut app = TestApp::new().await;
    let logged = buffer();
    let _capture = fgbudget_logging::capture(logged.clone());
    let slow = |logged: &LogBuffer| {
        let query = LogQuery {
            text: Some("slow request".to_owned()),
            ..LogQuery::default()
        };
        logged.search(&query, 0, 10).1
    };
    // The default never warns.
    app.get("/info", None).await;
    assert_eq!(slow(&logged), 0);
    // With a threshold of a millisecond, an upload is slow.
    app.set_observe(Observe {
        slow_request_ms: 1,
        ..Observe::default()
    });
    let token = app.sign_in(ada()).await;
    app.uploaded(&token, HOME).await;
    assert!(
        slow(&logged) >= 1,
        "an upload takes longer than a millisecond"
    );
}

#[tokio::test]
async fn the_session_probe_before_sign_in_is_refused_without_a_warning() {
    let app = TestApp::new().await;
    let logged = buffer();
    let _capture = fgbudget_logging::capture(logged.clone());
    // What every page load asks before anyone signed in.
    let reply = app.api(Method::GET, "/session", None, None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    let lines = everything(&logged);
    let refused: Vec<&LogEntry> = lines
        .iter()
        .filter(|line| line.message == "request refused")
        .collect();
    let [line] = &refused[..] else {
        panic!("one refusal is one line: {lines:?}");
    };
    assert_eq!(line.level, Level::Debug);
    assert_eq!(line.fields["status"], 401);
    assert_eq!(line.fields["route"], "/api/v1/session");
    for line in &lines {
        assert!(line.level < Level::Warn, "the probe raised {line:?}");
    }
}

#[tokio::test]
async fn a_refusal_that_is_the_clients_doing_reads_at_info_not_as_an_error() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let logged = buffer();
    let _capture = fgbudget_logging::capture(logged.clone());
    let reply = app
        .api(Method::GET, "/no-such-route", Some(&token), None)
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);
    let lines = everything(&logged);
    let refused: Vec<&LogEntry> = lines
        .iter()
        .filter(|line| line.message == "request refused")
        .collect();
    let [line] = &refused[..] else {
        panic!("one refusal is one line: {lines:?}");
    };
    assert_eq!(line.level, Level::Info);
    assert!(!lines.iter().any(|line| line.message == "request error"));
}
