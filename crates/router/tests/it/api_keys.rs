use crate::support;

use crate::support::{TestApp, ada};
use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CACHE_CONTROL};
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};

const KEYS: &str = "/api/v1/api-keys";

/// Mints a key as a signed-in user and returns its id and the key itself.
async fn mint(app: &TestApp, session: &str, read_only: bool) -> (i64, String) {
    let body = json!({"data": {"name": "agent", "read_only": read_only}});
    let reply = app.post(KEYS, Some(session), body).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    assert_eq!(reply.headers[CACHE_CONTROL], "no-store");
    let data = &reply.json()["data"];
    let secret = data["secret"].as_str().unwrap().to_owned();
    assert!(secret.starts_with("fgb_"));
    assert!(secret.starts_with(data["key"]["prefix"].as_str().unwrap()));
    (data["key"]["id"].as_i64().unwrap(), secret)
}

async fn bearer(
    app: &TestApp,
    method: Method,
    path: &str,
    key: &str,
    body: Value,
) -> support::Reply {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(AUTHORIZATION, format!("Bearer {key}"))
        .header("content-type", "application/json");
    app.send(request.body(Body::from(body.to_string())).unwrap())
        .await
}

#[tokio::test]
async fn a_key_acts_as_its_user_and_is_shown_once() {
    let app = TestApp::new().await;
    let session = app.sign_in(ada()).await;
    let (id, key) = mint(&app, &session, false).await;

    // Both places a client can put it, on both protocols.
    let who = bearer(&app, Method::GET, "/account/validate", &key, json!({})).await;
    assert_eq!(who.status, StatusCode::OK, "{}", who.body);
    assert_eq!(who.json()["data"]["userName"], "ada");
    assert_eq!(
        app.get("/account/validate", Some(&key)).await.status,
        StatusCode::OK
    );
    // A key that may write passes a writing route's guard.
    let write = app
        .post("/account/change-password", Some(&key), json!({}))
        .await;
    assert_eq!(write.json()["details"], "password-auth-not-active");

    let list = app.get(KEYS, Some(&key)).await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let listed = &list.json()["data"][0];
    assert_eq!(listed["id"], id);
    assert_eq!(listed["name"], "agent");
    assert!(listed["last_used_at"].is_i64());
    // Neither the key nor its hash is ever listed.
    assert!(!list.body.contains(&key) && listed.get("key_hash").is_none());

    // A key manages no keys, its own included.
    let body = json!({"data": {"name": "more", "read_only": false}});
    assert_eq!(
        app.post(KEYS, Some(&key), body).await.status,
        StatusCode::FORBIDDEN
    );
    let path = format!("{KEYS}/{id}");
    let revoke = app.json(Method::DELETE, &path, Some(&key), json!({})).await;
    assert_eq!(revoke.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn a_read_only_key_reads_and_is_refused_every_write() {
    let app = TestApp::new().await;
    let session = app.sign_in(ada()).await;
    let (_, key) = mint(&app, &session, true).await;

    assert_eq!(
        app.get("/account/validate", Some(&key)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        app.get("/admin/users", Some(&key)).await.status,
        StatusCode::OK
    );
    assert_eq!(app.get(KEYS, Some(&key)).await.status, StatusCode::OK);

    // Refused by the guard, before any handler: the admin's own check never runs.
    let new = json!({"userName": "bo", "role": "ADMIN"});
    let reply = app.post("/admin/users", Some(&key), new.clone()).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(
        reply.body,
        r#"{"status":"error","reason":"forbidden","details":"api-key-read-only"}"#
    );
    let reply = bearer(&app, Method::POST, "/admin/users", &key, new).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let users = app.get("/admin/users", Some(&session)).await.json();
    assert_eq!(users.as_array().unwrap().len(), 1);

    let body = json!({"data": {"name": "more", "read_only": false}});
    assert_eq!(
        app.post(KEYS, Some(&key), body).await.status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_revoked_key_is_refused_at_once() {
    let app = TestApp::new().await;
    let session = app.sign_in(ada()).await;
    let (id, key) = mint(&app, &session, false).await;
    assert_eq!(
        app.get("/account/validate", Some(&key)).await.status,
        StatusCode::OK
    );

    let path = format!("{KEYS}/{id}");
    let revoked = app
        .json(Method::DELETE, &path, Some(&session), json!({}))
        .await;
    assert_eq!(revoked.status, StatusCode::OK, "{}", revoked.body);
    let reply = app.get("/account/validate", Some(&key)).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        reply.body,
        r#"{"status":"error","reason":"unauthorized","details":"token-not-found"}"#
    );
    assert_eq!(
        app.get(KEYS, Some(&key)).await.status,
        StatusCode::UNAUTHORIZED
    );
    // Still listed, marked revoked; revoking it again finds nothing.
    let list = app.get(KEYS, Some(&session)).await.json();
    assert!(list["data"][0]["revoked_at"].is_i64());
    let again = app
        .json(Method::DELETE, &path, Some(&session), json!({}))
        .await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    let unknown = app.get("/account/validate", Some("fgb_never-minted")).await;
    assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_user_sees_and_revokes_only_their_own_keys() {
    let app = TestApp::new().await;
    let ada_session = app.sign_in(ada()).await;
    let new = json!({"userName": "bo", "role": "ADMIN", "enabled": true});
    app.post("/admin/users", Some(&ada_session), new).await;
    let bo_session = app
        .sign_in(json!({"sub": "77aa", "preferred_username": "bo"}))
        .await;
    let (id, key) = mint(&app, &ada_session, false).await;

    // An admin too: keys are their user's alone.
    assert_eq!(
        app.get(KEYS, Some(&bo_session)).await.json()["data"],
        json!([])
    );
    let path = format!("{KEYS}/{id}");
    let reply = app
        .json(Method::DELETE, &path, Some(&bo_session), json!({}))
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.get("/account/validate", Some(&key)).await.status,
        StatusCode::OK
    );

    for body in [
        json!({"data": {"name": "", "read_only": true}}),
        json!({"data": {"name": "x"}}),
    ] {
        let reply = app.post(KEYS, Some(&ada_session), body).await;
        assert!(reply.status.is_client_error(), "{}", reply.body);
    }
    assert_eq!(
        app.get("/api/v1/nothing-here", None).await.status,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn active_key_pages_skip_revoked_rows_before_the_limit_and_keep_the_owner_scope() {
    let app = TestApp::new().await;
    let (owner, other, _) = support::three_users(&app).await;
    let (old, _) = mint(&app, &owner, true).await;
    let (new, _) = mint(&app, &owner, true).await;
    let (revoked, _) = mint(&app, &owner, false).await;
    mint(&app, &other, false).await;
    let reply = app
        .json(
            Method::DELETE,
            &format!("{KEYS}/{revoked}"),
            Some(&owner),
            json!({}),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK);
    let default = app.api_get("/api-keys/page?size=1", &owner).await;
    assert_eq!(default["items"][0]["id"], revoked);
    let page = app
        .api_get("/api-keys/page?active=true&size=1", &owner)
        .await;
    assert_eq!(page["items"][0]["id"], new);
    let after = page["next"].as_str().unwrap();
    let next = app
        .api_get(
            &format!("/api-keys/page?active=true&size=1&after={after}"),
            &owner,
        )
        .await;
    assert_eq!(next["items"][0]["id"], old);
    assert_eq!(next["next"], Value::Null);
}
