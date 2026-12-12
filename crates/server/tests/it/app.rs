use axum::Router;
use axum::body::Body;
use axum::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::http::{Request, StatusCode};
use fgbudget_config::Rum;
use fgbudget_handlers::{AppState, Observe, SignInSettings};
use fgbudget_handlers_proposals::Filing;
use std::sync::Arc;
use tower::ServiceExt;

async fn get(app: &Router, path: &str) -> (StatusCode, String, String) {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert!(response.headers().contains_key(CONTENT_SECURITY_POLICY));
    let status = response.status();
    let content_type = response.headers().get(CONTENT_TYPE);
    let content_type = content_type
        .map_or("", |value| value.to_str().unwrap())
        .to_owned();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        content_type,
        String::from_utf8(bytes.to_vec()).unwrap(),
    )
}

#[tokio::test]
async fn the_public_agent_guide_needs_no_budget_or_ui_bundle() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let state = AppState::new(
        env!("CARGO_PKG_VERSION"),
        "26.10.0",
        db,
        data.path(),
        SignInSettings::default(),
        Arc::new(Filing),
    );
    let ui = tempfile::tempdir().unwrap();
    std::fs::write(ui.path().join("index.html"), "<title>Web UI</title>").unwrap();
    for directory in [None, Some(ui.path().to_owned())] {
        let app = fgbudget_server::app(state.clone(), directory);
        let (status, content_type, guide) = get(&app, "/llms.txt").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(content_type, "text/markdown; charset=utf-8");
        assert!(guide.starts_with("# fgbudget\n\n> "));
        assert!(guide.contains("`list_budgets`") && guide.contains("`tools/list`"));
        let head = Request::head("/llms.txt").body(Body::empty()).unwrap();
        let reply = app.clone().oneshot(head).await.unwrap();
        assert_eq!(reply.status(), StatusCode::OK);
        assert!(
            axum::body::to_bytes(reply.into_body(), 0)
                .await
                .unwrap()
                .is_empty()
        );
        let peer = std::net::SocketAddr::from(([127, 0, 0, 1], 12345));
        let request = Request::post("/mcp")
            .extension(axum::extract::ConnectInfo(peer))
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        assert_eq!(
            app.oneshot(request).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );
    }
}

#[tokio::test]
async fn the_web_ui_answers_what_no_route_does() {
    let ui = tempfile::tempdir().unwrap();
    std::fs::write(ui.path().join("index.html"), "<title>fgbudget</title>").unwrap();
    std::fs::write(ui.path().join("bootstrap.js"), "// boot").unwrap();
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let state = AppState::new(
        env!("CARGO_PKG_VERSION"),
        "26.10.0",
        db,
        data.path(),
        SignInSettings::default(),
        Arc::new(Filing),
    );
    let app = fgbudget_server::app(state, Some(ui.path().to_owned()));

    let request = Request::get("/mcp/oauth/consent")
        .body(Body::empty())
        .unwrap();
    let consent = app.clone().oneshot(request).await.unwrap();
    let policy = consent.headers()[CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert!(
        policy.contains("default-src 'none'") && policy.contains("form-action 'self';"),
        "{policy}"
    );

    let (status, content_type, body) = get(&app, "/info").await;
    assert_eq!(
        (status, content_type.as_str()),
        (StatusCode::OK, "application/json")
    );
    assert!(body.starts_with(r#"{"build":"#), "{body}");

    let (status, content_type, body) = get(&app, "/bootstrap.js").await;
    assert_eq!(
        (status, content_type.as_str()),
        (StatusCode::OK, "text/javascript")
    );
    assert_eq!(body, "// boot");

    // A client route gets the page; a missing file and a path that climbs out do not.
    let (status, _, body) = get(&app, "/budget/2026-11").await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::OK, "<title>fgbudget</title>")
    );
    // Where a sign-in returns to: the page reads the token from the address and strips it.
    let (status, content_type, body) = get(&app, "/openid-cb?token=invented-token").await;
    assert_eq!(
        (status, content_type.as_str(), body.as_str()),
        (
            StatusCode::OK,
            "text/html; charset=utf-8",
            "<title>fgbudget</title>"
        )
    );
    assert_eq!(get(&app, "/missing.js").await.0, StatusCode::NOT_FOUND);
    assert_eq!(get(&app, "/../secret.txt").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn rum_off_by_default_allows_no_other_origin_and_about_never_carries_it() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let state = AppState::new(
        env!("CARGO_PKG_VERSION"),
        "26.10.0",
        db,
        data.path(),
        SignInSettings::default(),
        Arc::new(Filing),
    );
    let policy_of = |app: Router| async move {
        let request = Request::get("/api/v1/about").body(Body::empty()).unwrap();
        let response = app.oneshot(request).await.unwrap();
        let policy = response.headers()[CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
        let policy = policy.to_owned();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let about: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        (policy, about)
    };

    let (policy, about) = policy_of(fgbudget_server::app(state.clone(), None)).await;
    assert!(about["data"].get("rum").is_none(), "{about}");
    assert!(policy.contains("connect-src 'self';"), "{policy}");
    assert!(!policy.contains("https://"), "{policy}");

    // Relayed through the page's own origin: the policy stays as it was.
    let relayed = Rum {
        site: String::new(),
        organization: "example".to_owned(),
        client_token: "invented-public-token".to_owned(),
        service: "fgbudget".to_owned(),
        env: "test".to_owned(),
        session_sample_rate: 100,
    };
    let direct = Rum {
        site: "rum.example.com".to_owned(),
        ..relayed.clone()
    };
    let with = |rum: Rum| {
        let observe = Observe {
            rum: Some(rum),
            ..Observe::default()
        };
        fgbudget_server::app(state.clone().with_observe(observe), None)
    };
    let (policy, about) = policy_of(with(relayed)).await;
    assert!(about["data"].get("rum").is_none(), "{about}");
    assert!(policy.contains("connect-src 'self';"), "{policy}");
    // Only a configured site widens the policy, and only `connect-src`, by that one origin.
    let (policy, about) = policy_of(with(direct)).await;
    assert!(about["data"].get("rum").is_none(), "{about}");
    assert!(
        policy.contains("connect-src 'self' https://rum.example.com;"),
        "{policy}"
    );
    assert_eq!(policy.matches("https://").count(), 1, "{policy}");
    assert!(
        policy.contains("script-src 'self' 'wasm-unsafe-eval';"),
        "{policy}"
    );
}
