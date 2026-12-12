use crate::support::{TestApp, ada};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use chrono::{Duration, Utc};
use fgbudget_auth::hash_secret;
use fgbudget_extractors::Access;
use fgbudget_orm::session::AuthMethod;
use fgbudget_queries::{NewSession, insert_session};
use fgbudget_route_table::Protocol;
use fgbudget_router::routes;
use serde_json::json;

const TOKEN_NOT_FOUND: &str =
    r#"{"status":"error","reason":"unauthorized","details":"token-not-found"}"#;

// The literals of PROTOCOL.md section 3, for a server whose one method is OpenID.
#[tokio::test]
async fn a_client_that_is_not_signed_in_is_told_to_use_openid() {
    let app = TestApp::new().await;
    let reply = app.get("/account/needs-bootstrap", None).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.body,
        r#"{"status":"ok","data":{"bootstrapped":true,"loginMethod":"openid","availableLoginMethods":[{"method":"openid","active":1,"displayName":"OpenID"}],"multiuser":true}}"#
    );
    let reply = app.get("/account/login-methods", None).await;
    assert_eq!(
        reply.body,
        r#"{"status":"ok","methods":[{"method":"openid","active":1,"displayName":"OpenID"}]}"#
    );
    // Express serves a path with or without its trailing slash.
    let slash = app.get("/account/login-methods/", None).await;
    assert_eq!(slash.body, reply.body);

    let reply = app
        .post("/account/bootstrap", None, json!({"password": "x"}))
        .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.body,
        r#"{"status":"error","reason":"already-bootstrapped"}"#
    );
}

#[tokio::test]
async fn validate_answers_who_the_token_is() {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let user_id = app.user_id(&token).await;
    let reply = app.get("/account/validate", Some(&token)).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.body,
        format!(
            r#"{{"status":"ok","data":{{"validated":true,"userName":"ada","permission":"ADMIN","userId":"{user_id}","displayName":"Ada Example","loginMethod":"openid","prefs":{{}}}}}}"#
        )
    );

    for token in [None, Some("not-a-token"), Some("")] {
        let reply = app.get("/account/validate", token).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
        assert_eq!(reply.body, TOKEN_NOT_FOUND);
    }

    // No passwords: an admin is told what upstream tells an OpenID session.
    let reply = app.post(
        "/account/change-password",
        Some(&token),
        json!({"password": "x"}),
    );
    let reply = reply.await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(
        reply.body,
        r#"{"status":"error","reason":"forbidden","details":"password-auth-not-active"}"#
    );
}

#[tokio::test]
async fn the_token_in_a_json_body_wins_over_the_header() {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let path = "/account/change-password";
    let in_body = app
        .post(path, Some("not-a-token"), json!({"token": token}))
        .await;
    assert_eq!(in_body.status, StatusCode::FORBIDDEN, "{}", in_body.body);
    let bad_body = app
        .post(path, Some(&token), json!({"token": "not-a-token"}))
        .await;
    assert_eq!(bad_body.status, StatusCode::UNAUTHORIZED);
    assert_eq!(bad_body.body, TOKEN_NOT_FOUND);
    // A falsy body token leaves the header's.
    let header = app.post(path, Some(&token), json!({"token": ""})).await;
    assert_eq!(header.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_expired_session_is_told_so_and_a_live_one_is_not() {
    let app = TestApp::new().await;
    let user_id = app.user_id(&app.sign_in(ada()).await).await;
    let now = Utc::now();
    for (token, seconds) in [("expired-token", -1), ("live-token", 60)] {
        let session = NewSession {
            token_hash: hash_secret(token),
            user_id: user_id.clone(),
            expires_at: Some(now + Duration::seconds(seconds)),
            auth_method: AuthMethod::Openid,
        };
        insert_session(&app.db, session, now).await.unwrap();
    }
    let expired = app.get("/account/validate", Some("expired-token")).await;
    assert_eq!(expired.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        expired.body,
        r#"{"status":"error","reason":"token-expired"}"#
    );
    let live = app.get("/account/validate", Some("live-token")).await;
    assert_eq!(live.status, StatusCode::OK);
}

#[tokio::test]
async fn every_route_that_is_not_public_refuses_a_request_without_a_token() {
    let app = TestApp::new().await;
    let public: Vec<(Method, &str)> = routes()
        .into_iter()
        .filter(|route| route.access.is_none())
        .map(|route| (route.method, route.path))
        .collect();
    // The public set is COMPATIBILITY.md's: a route added to it must be added there.
    let expected = [
        (Method::GET, "/info"),
        (Method::GET, "/account/needs-bootstrap"),
        (Method::POST, "/account/bootstrap"),
        (Method::GET, "/account/login-methods"),
        (Method::POST, "/account/login"),
        (Method::GET, "/openid/callback"),
        (Method::POST, "/openid/config"),
        (Method::GET, "/admin/owner-created"),
        (Method::POST, "/sign-in"),
        (Method::POST, "/session/cookie"),
        (Method::GET, "/about"),
        (Method::GET, "/.well-known/oauth-protected-resource/mcp"),
        (Method::GET, "/.well-known/oauth-protected-resource"),
        (Method::GET, "/.well-known/oauth-authorization-server"),
        (Method::GET, "/mcp/oauth/authorize"),
        (Method::GET, "/authorize"),
        (Method::GET, "/mcp/oauth/upstream"),
        (Method::GET, "/mcp/oauth/consent.css"),
        (Method::GET, "/mcp/oauth/consent"),
        (Method::POST, "/mcp/oauth/consent"),
        (Method::POST, "/mcp/oauth/token"),
        (Method::POST, "/token"),
        (Method::POST, "/mcp/oauth/revoke"),
    ];
    assert_eq!(public, expected);

    for route in routes().into_iter().filter(|route| route.access.is_some()) {
        // Only a GET may be a route a read-only key reaches.
        assert!(route.access != Some(Access::Read) || route.method == Method::GET);
        let path = match route.protocol {
            Protocol::Actual | Protocol::Mcp => route.path.to_owned(),
            Protocol::Api => format!("/api/v1{}", route.path.replace("{api_key}", "1")),
        };
        let request = Request::builder().method(route.method.clone()).uri(&path);
        let reply = app.send(request.body(Body::empty()).unwrap()).await;
        assert_eq!(
            reply.status,
            StatusCode::UNAUTHORIZED,
            "{} {path}",
            route.method
        );
        if route.protocol == Protocol::Actual {
            assert_eq!(reply.body, TOKEN_NOT_FOUND, "{} {path}", route.method);
        }
    }
}
