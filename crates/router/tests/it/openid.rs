use crate::support::provider::{CLIENT_ID, REDIRECT_URI};
use crate::support::{PUBLIC_URL, TestApp, ada};
use axum::http::StatusCode;
use axum::http::header::{CACHE_CONTROL, LOCATION};
use chrono::{Duration, Utc};
use fgbudget_config::{TokenExpiration, UserCreationMode};
use fgbudget_orm::pending_openid_request as pending;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, sea_query::Expr};
use serde_json::json;

fn error(reason: &str) -> String {
    format!(r#"{{"status":"error","reason":"{reason}"}}"#)
}

#[tokio::test]
async fn the_first_sign_in_creates_the_owner_and_hands_the_client_its_token() {
    let app = TestApp::new().await;
    assert_eq!(app.get("/admin/owner-created/", None).await.body, "false");

    let authorization = app.begin_login().await;
    assert!(
        authorization
            .as_str()
            .starts_with(&format!("{}/authorize?", app.provider.issuer))
    );
    let sent: Vec<(String, String)> = authorization.query_pairs().into_owned().collect();
    let parameter = |name: &str| {
        sent.iter()
            .find(|(key, _)| key == name)
            .map(|(_, v)| v.as_str())
    };
    assert_eq!(parameter("response_type"), Some("code"));
    assert_eq!(parameter("client_id"), Some(CLIENT_ID));
    assert_eq!(parameter("redirect_uri"), Some(REDIRECT_URI));
    assert_eq!(parameter("scope"), Some("openid email profile"));
    assert_eq!(parameter("code_challenge_method"), Some("S256"));
    assert_eq!(parameter("code_challenge").map(str::len), Some(43));
    assert_eq!(parameter("nonce"), None);

    let reply = app.finish_login(&authorization, ada()).await;
    assert_eq!(reply.status, StatusCode::FOUND, "{}", reply.body);
    assert_eq!(reply.headers[CACHE_CONTROL], "no-store");
    let location = reply.headers[LOCATION].to_str().unwrap();
    let token = location
        .strip_prefix(&format!("{PUBLIC_URL}/openid-cb?token="))
        .unwrap();

    let who = app.get("/account/validate", Some(token)).await.json();
    assert_eq!(who["data"]["userName"], "ada");
    assert_eq!(who["data"]["permission"], "ADMIN");
    assert_eq!(app.get("/admin/owner-created/", None).await.body, "true");
    let users = app.get("/admin/users/", Some(token)).await.json();
    assert_eq!(users[0]["owner"], true);

    // The answer of one sign-in cannot be played twice: its state is spent.
    let again = app.finish_login(&authorization, ada()).await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST);
    assert_eq!(again.body, error("invalid-or-expired-state"));
}

#[tokio::test]
async fn manual_creation_admits_only_users_an_admin_made() {
    let app = TestApp::new().await;
    let owner = app.sign_in(ada()).await;
    let bo = json!({"sub": "77aa", "email": "bo@example.test"});

    let refused = app.finish_login(&app.begin_login().await, bo.clone()).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.body, error("openid-grant-failed"));

    let new = json!({"userName": "bo@example.test", "role": "BASIC", "enabled": true});
    let created = app.post("/admin/users", Some(&owner), new).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    let token = app.sign_in(bo.clone()).await;
    let who = app.get("/account/validate", Some(&token)).await.json();
    assert_eq!(who["data"]["permission"], "BASIC");
    assert_eq!(who["data"]["userId"], created.json()["data"]["id"]);

    // Disabled: the session ends at once and the provider's word no longer signs them in.
    let mut edit = new_user_edit(&created.json()["data"]["id"]);
    edit["enabled"] = json!(false);
    let disabled = app.json(
        axum::http::Method::PATCH,
        "/admin/users",
        Some(&owner),
        edit,
    );
    assert_eq!(disabled.await.status, StatusCode::OK);
    assert_eq!(
        app.get("/account/validate", Some(&token)).await.status,
        StatusCode::UNAUTHORIZED
    );
    let refused = app.finish_login(&app.begin_login().await, bo).await;
    assert_eq!(refused.body, error("openid-grant-failed"));

    let nobody = app
        .finish_login(&app.begin_login().await, json!({"name": "No One"}))
        .await;
    assert_eq!(
        nobody.body,
        error("openid-grant-failed: no identification was found")
    );
}

fn new_user_edit(id: &serde_json::Value) -> serde_json::Value {
    json!({"id": id, "userName": "bo@example.test", "role": "BASIC", "enabled": true})
}

#[tokio::test]
async fn login_creation_gives_a_new_identity_a_basic_account() {
    let app = TestApp::with(UserCreationMode::Login, TokenExpiration::Seconds(600)).await;
    app.sign_in(ada()).await;
    let token = app.sign_in(json!({"sub": "77aa", "login": "bo"})).await;
    let who = app.get("/account/validate", Some(&token)).await.json();
    assert_eq!(who["data"]["userName"], "bo");
    assert_eq!(who["data"]["permission"], "BASIC");
    assert_eq!(who["data"]["displayName"], "bo");
}

#[tokio::test]
async fn a_state_past_its_end_or_never_issued_is_refused() {
    let app = TestApp::new().await;
    let authorization = app.begin_login().await;
    let past = Utc::now() - Duration::seconds(1);
    pending::Entity::update_many()
        .col_expr(pending::Column::ExpiresAt, Expr::value(past))
        .filter(pending::Column::State.is_not_null())
        .exec(&app.db)
        .await
        .unwrap();
    let late = app.finish_login(&authorization, ada()).await;
    assert_eq!(late.status, StatusCode::BAD_REQUEST);
    assert_eq!(late.body, error("invalid-or-expired-state"));
    assert_eq!(app.get("/admin/owner-created", None).await.body, "false");

    let unknown = app
        .get("/openid/callback?code=c&state=never-issued", None)
        .await;
    assert_eq!(unknown.body, error("invalid-or-expired-state"));
    let no_code = app.get("/openid/callback?state=s", None).await;
    assert_eq!(no_code.body, error("missing-authorization-code"));
    let no_state = app.get("/openid/callback?code=c", None).await;
    assert_eq!(no_state.body, error("missing-state"));

    // A code the provider never issued, with a state that is good.
    let authorization = app.begin_login().await;
    let state = authorization
        .query_pairs()
        .find(|(key, _)| key == "state")
        .unwrap()
        .1;
    let forged = app
        .get(&format!("/openid/callback?code=forged&state={state}"), None)
        .await;
    assert_eq!(forged.status, StatusCode::BAD_REQUEST);
    assert_eq!(forged.body, error("openid-grant-failed"));
}

#[tokio::test]
async fn a_sign_in_may_only_return_to_this_server_or_localhost_and_failures_are_limited() {
    let app = TestApp::new().await;
    let local = json!({"loginMethod": "openid", "returnUrl": "http://localhost:5173"});
    assert_eq!(
        app.post("/account/login", None, local).await.status,
        StatusCode::OK
    );
    // Whatever method is asked for, the server has one.
    let password = json!({"loginMethod": "password", "password": "x", "returnUrl": PUBLIC_URL});
    assert_eq!(
        app.post("/account/login", None, password).await.status,
        StatusCode::OK
    );

    let invalid = [
        json!({"loginMethod": "openid", "returnUrl": "https://evil.example.test"}),
        json!({"loginMethod": "openid", "returnUrl": "not a url"}),
        json!({"loginMethod": "openid"}),
        json!({"returnUrl": "https://budget.example.test.evil.example.test"}),
        json!({"returnUrl": "javascript:alert(1)"}),
    ];
    for body in invalid {
        let reply = app.post("/account/login", None, body.clone()).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{body}");
    }
    // Upstream's limit: five failures in the window, then nothing more from this address,
    // not even a request that would have passed.
    let good = json!({"loginMethod": "openid", "returnUrl": PUBLIC_URL});
    let limited = app.post("/account/login", None, good).await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.body, error("too-many-requests"));
}

#[tokio::test]
async fn sign_in_starts_from_one_address_are_limited_even_when_each_succeeds() {
    let app = TestApp::new().await;
    let good = json!({"loginMethod": "openid", "returnUrl": PUBLIC_URL});
    // Each start holds a pending sign-in: one address gets thirty in its window.
    for start in 0..30 {
        let reply = app.post("/account/login", None, good.clone()).await;
        assert_eq!(reply.status, StatusCode::OK, "start {start}");
    }
    let flood = app.post("/account/login", None, good).await;
    assert_eq!(flood.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(flood.body, error("too-many-requests"));
    let pending = pending::Entity::find().all(&app.db).await.unwrap();
    assert_eq!(pending.len(), 30, "no row for the refused start");
}

#[tokio::test]
async fn an_invalid_return_url_is_refused_with_upstreams_reason() {
    let app = TestApp::new().await;
    let body = json!({"loginMethod": "openid", "returnUrl": "https://evil.example.test"});
    let reply = app.post("/account/login", None, body).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.body, error("Invalid redirect URL"));

    // The provider is fixed by configuration, and its secret is never handed out.
    let owner = app.sign_in(ada()).await;
    for path in ["/openid/enable", "/openid/disable"] {
        let reply = app.post(path, Some(&owner), json!({})).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(reply.json()["details"], "openid-set-by-configuration");
    }
    let config = app
        .post("/openid/config", None, json!({"password": "x"}))
        .await;
    assert_eq!(config.status, StatusCode::BAD_REQUEST);
    assert_eq!(config.body, error("already-bootstraped"));
}

#[tokio::test]
async fn an_email_shaped_preferred_username_signs_in_as_exactly_that_account() {
    let app = TestApp::new().await;
    let owner = app.sign_in(ada()).await;
    let new = json!({"userName": "cy.d@example.test", "role": "BASIC", "enabled": true});
    let created = app.post("/admin/users", Some(&owner), new).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);

    let claims = |name: &str| json!({"sub": "99cc", "preferred_username": name});
    let token = app.sign_in(claims("cy.d@example.test")).await;
    let who = app.get("/account/validate", Some(&token)).await.json();
    assert_eq!(who["data"]["userName"], "cy.d@example.test");
    assert_eq!(who["data"]["userId"], created.json()["data"]["id"]);

    // Another case, the name without its domain or a look-alike is somebody else.
    for other in ["Cy.D@example.test", "cy.d", "cy_d@example.test"] {
        let refused = app
            .finish_login(&app.begin_login().await, claims(other))
            .await;
        assert_eq!(refused.body, error("openid-grant-failed"), "{other}");
    }
}
