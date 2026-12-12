//! The web UI's session cookie through the real router: where it is set, which requests may
//! ride on it, what clears it, and that no Actual route reads it. Everyone is invented.

use crate::support::{PUBLIC_URL, Reply, TestApp, ada};
use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use chrono::{Duration, Utc};
use fgbudget_auth::hash_secret;
use fgbudget_config::{TokenExpiration, UserCreationMode};
use fgbudget_orm::session::AuthMethod;
use fgbudget_queries::{NewSession, insert_session};
use serde_json::{Value, json};

const CLEARED: &str =
    "__Host-fgbudget_session=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict; Secure";
const AUTHORIZATION: &str = "authorization";
const COOKIE: &str = "cookie";
const HOST: &str = "host";
const MARKER: (&str, &str) = ("x-fgbudget-request", "1");
const OWN_ORIGIN: (&str, &str) = ("origin", PUBLIC_URL);
const TOKEN_NOT_FOUND: &str =
    r#"{"status":"error","reason":"unauthorized","details":"token-not-found"}"#;

/// One request with these headers and, when there is `data`, the API's JSON envelope.
async fn ask(
    app: &TestApp,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    data: Option<Value>,
) -> Reply {
    let mut request = Request::builder().method(method).uri(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let body = match data {
        Some(data) => {
            request = request.header(CONTENT_TYPE, "application/json");
            Body::from(json!({ "data": data }).to_string())
        }
        None => Body::empty(),
    };
    app.send(request.body(body).unwrap()).await
}

/// Trades a credential for the cookie as the web UI does, from the server's own page.
async fn trade(app: &TestApp, credential: &str) -> Reply {
    let bearer = format!("Bearer {credential}");
    let headers = [(AUTHORIZATION, bearer.as_str()), MARKER, OWN_ORIGIN];
    ask(app, Method::POST, "/api/v1/session/cookie", &headers, None).await
}

/// The `name=value` a browser sends back for the `Set-Cookie` of an answer.
fn sent_back(reply: &Reply) -> String {
    let set = reply.headers[SET_COOKIE].to_str().unwrap();
    set.split(';').next().unwrap().to_owned()
}

/// Ada signed in and her token traded: the token, and the cookie her browser now sends.
async fn browser(app: &TestApp) -> (String, String) {
    let token = app.sign_in(ada()).await;
    let traded = trade(app, &token).await;
    assert_eq!(traded.status, StatusCode::NO_CONTENT, "{}", traded.body);
    let cookie = sent_back(&traded);
    (token, cookie)
}

/// The code of a refusal's first error.
fn code(reply: &Reply) -> String {
    let errors = reply.json()["errors"].take();
    let first = errors.as_object().unwrap().values().next().unwrap().clone();
    first[0]["code"].as_str().unwrap().to_owned()
}

/// A write as the web UI sends it but for `extra`: the cookie, a new budget's name.
async fn write(app: &TestApp, cookie: &str, extra: &[(&str, &str)]) -> Reply {
    let mut headers = vec![(COOKIE, cookie)];
    headers.extend_from_slice(extra);
    let named = Some(json!({"name": "Home"}));
    ask(app, Method::POST, "/api/v1/budgets", &headers, named).await
}

async fn budgets(app: &TestApp, token: &str) -> Value {
    app.api_get("/budgets", token).await
}

#[tokio::test]
async fn session_cookie_is_set_with_the_host_prefix_for_an_https_public_url() {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let traded = trade(&app, &token).await;
    assert_eq!(traded.status, StatusCode::NO_CONTENT, "{}", traded.body);
    // The token is in the cookie and nowhere else, and no cache may keep the answer.
    assert_eq!(traded.body, "");
    assert_eq!(traded.headers["cache-control"], "no-store");
    assert_eq!(
        traded.headers[SET_COOKIE].to_str().unwrap(),
        format!(
            "__Host-fgbudget_session={token}; Max-Age=34560000; Path=/; HttpOnly; \
             SameSite=Strict; Secure"
        )
    );
    assert_eq!(traded.headers.get_all(SET_COOKIE).iter().count(), 1);
}

#[tokio::test]
async fn session_cookie_is_plain_for_an_http_public_url_and_for_none() {
    let mut app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let expected =
        format!("fgbudget_session={token}; Max-Age=34560000; Path=/; HttpOnly; SameSite=Strict");
    let bearer = format!("Bearer {token}");
    let bearer = (AUTHORIZATION, bearer.as_str());
    let path = "/api/v1/session/cookie";

    app.set_public_url(Some("http://budget.example.test:8080"));
    let own = ("origin", "http://budget.example.test:8080");
    let traded = ask(&app, Method::POST, path, &[bearer, MARKER, own], None).await;
    assert_eq!(traded.status, StatusCode::NO_CONTENT, "{}", traded.body);
    assert_eq!(traded.headers[SET_COOKIE].to_str().unwrap(), expected);
    // The https origin is no longer this server's.
    let other = ask(
        &app,
        Method::POST,
        path,
        &[bearer, MARKER, OWN_ORIGIN],
        None,
    )
    .await;
    assert_eq!(other.status, StatusCode::FORBIDDEN, "{}", other.body);

    // With no public URL the request's own Host says which origin is the server's.
    app.set_public_url(None);
    let host = (HOST, "127.0.0.1:5006");
    let own = ("origin", "http://127.0.0.1:5006");
    let traded = ask(&app, Method::POST, path, &[bearer, MARKER, host, own], None).await;
    assert_eq!(traded.status, StatusCode::NO_CONTENT, "{}", traded.body);
    assert_eq!(traded.headers[SET_COOKIE].to_str().unwrap(), expected);
    let cookie = sent_back(&traded);
    let read = [(COOKIE, cookie.as_str())];
    let session = ask(&app, Method::GET, "/api/v1/session", &read, None).await;
    assert_eq!(session.status, StatusCode::OK, "{}", session.body);
    let elsewhere = ("origin", "http://127.0.0.1:5007");
    let refused = write(&app, &cookie, &[MARKER, host, elsewhere]).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    let made = write(&app, &cookie, &[MARKER, host, own]).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
}

#[tokio::test]
async fn session_cookie_ends_with_a_session_that_ends() {
    let app = TestApp::with(UserCreationMode::Manual, TokenExpiration::Seconds(3600)).await;
    let token = app.sign_in(ada()).await;
    let traded = trade(&app, &token).await;
    let set = traded.headers[SET_COOKIE].to_str().unwrap();
    let max_age = set
        .split("; ")
        .find_map(|part| part.strip_prefix("Max-Age="));
    let max_age: i64 = max_age.unwrap().parse().unwrap();
    assert!((3500..=3600).contains(&max_age), "{set}");
}

#[tokio::test]
async fn session_cookie_is_accepted_on_a_get() {
    let app = TestApp::new().await;
    let (_token, cookie) = browser(&app).await;
    let read = [(COOKIE, cookie.as_str())];
    let session = ask(&app, Method::GET, "/api/v1/session", &read, None).await;
    assert_eq!(session.status, StatusCode::OK, "{}", session.body);
    assert_eq!(
        session.json()["data"]["user"]["display_name"],
        "Ada Example"
    );
    assert!(session.headers.get(SET_COOKIE).is_none());
    // Beside other cookies too, as a browser sends them.
    let among = format!("theme=dark; {cookie}; other=1");
    let read = [(COOKIE, among.as_str())];
    let session = ask(&app, Method::GET, "/api/v1/session", &read, None).await;
    assert_eq!(session.status, StatusCode::OK, "{}", session.body);
}

#[tokio::test]
async fn session_cookie_post_without_the_request_header_is_refused() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    for extra in [vec![], vec![OWN_ORIGIN], vec![("x-fgbudget-request", "0")]] {
        let refused = write(&app, &cookie, &extra).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        assert_eq!(code(&refused), "unauthorized");
        // A live cookie is not taken back for a request that was not the page's.
        assert!(refused.headers.get(SET_COOKIE).is_none());
    }
    assert_eq!(budgets(&app, &token).await, json!([]));
}

#[tokio::test]
async fn session_cookie_post_from_a_cross_site_origin_is_refused() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    for origin in [
        "https://evil.example.test",
        "http://budget.example.test",
        "https://budget.example.test:8443",
        "null",
    ] {
        let refused = write(&app, &cookie, &[MARKER, ("origin", origin)]).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{origin}");
        assert_eq!(code(&refused), "unauthorized", "{origin}");
    }
    assert_eq!(budgets(&app, &token).await, json!([]));
}

#[tokio::test]
async fn session_cookie_post_with_a_cross_site_fetch_is_refused() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    for site in ["cross-site", "same-site", "none"] {
        let fetch = ("sec-fetch-site", site);
        let refused = write(&app, &cookie, &[MARKER, OWN_ORIGIN, fetch]).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{site}");
        assert_eq!(code(&refused), "unauthorized", "{site}");
    }
    assert_eq!(budgets(&app, &token).await, json!([]));
}

#[tokio::test]
async fn session_cookie_same_origin_post_with_the_header_is_accepted() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    let fetch = ("sec-fetch-site", "same-origin");
    let made = write(&app, &cookie, &[MARKER, OWN_ORIGIN, fetch]).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.json()["data"]["name"], "Home");
    // A client that sends no Origin at all still has to send the header.
    let bare = write(&app, &cookie, &[MARKER]).await;
    assert_eq!(bare.status, StatusCode::CONFLICT, "{}", bare.body);
    assert_eq!(budgets(&app, &token).await.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn session_cookie_sign_out_clears_it_and_the_old_cookie_is_refused() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    let headers = [(COOKIE, cookie.as_str()), MARKER, OWN_ORIGIN];
    let out = ask(&app, Method::POST, "/api/v1/sign-out", &headers, None).await;
    assert_eq!(out.status, StatusCode::OK, "{}", out.body);
    assert_eq!(out.headers[SET_COOKIE], CLEARED);

    let read = [(COOKIE, cookie.as_str())];
    let after = ask(&app, Method::GET, "/api/v1/session", &read, None).await;
    assert_eq!(after.status, StatusCode::UNAUTHORIZED, "{}", after.body);
    assert_eq!(code(&after), "unauthenticated");
    assert_eq!(after.headers[SET_COOKIE], CLEARED);
    // The session is over for its token as well, wherever it is presented.
    let by_header = app.api(Method::GET, "/session", Some(&token), None).await;
    assert_eq!(by_header.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn session_cookie_of_an_expired_or_unknown_session_is_refused_and_cleared() {
    let app = TestApp::new().await;
    let (token, _cookie) = browser(&app).await;
    let now = Utc::now();
    let expired = NewSession {
        token_hash: hash_secret("expired-cookie-token"),
        user_id: app.user_id(&token).await,
        expires_at: Some(now - Duration::seconds(1)),
        auth_method: AuthMethod::Openid,
    };
    insert_session(&app.db, expired, now).await.unwrap();

    for (value, message) in [
        ("expired-cookie-token", "The session has expired"),
        ("never-issued-cookie-token", "Authentication required"),
        ("not a token", "Authentication required"),
    ] {
        let cookie = format!("__Host-fgbudget_session={value}");
        let read = [(COOKIE, cookie.as_str())];
        let refused = ask(&app, Method::GET, "/api/v1/session", &read, None).await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{value}");
        assert_eq!(code(&refused), "unauthenticated", "{value}");
        assert!(refused.body.contains(message), "{value}: {}", refused.body);
        assert_eq!(refused.headers[SET_COOKIE], CLEARED, "{value}");
    }
    // Nothing is cleared for a request that carried no cookie.
    let nobody = ask(&app, Method::GET, "/api/v1/session", &[], None).await;
    assert_eq!(nobody.status, StatusCode::UNAUTHORIZED);
    assert!(nobody.headers.get(SET_COOKIE).is_none());
}

#[tokio::test]
async fn session_cookie_absent_a_header_token_still_works_and_wins_when_both_are_sent() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    // No cookie, no request header: a client outside a browser is not asked for either.
    let made = app
        .api(
            Method::POST,
            "/budgets",
            Some(&token),
            Some(json!({"name": "Home"})),
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);

    // A header that names nobody is not rescued by a good cookie, and the cookie stays.
    let both = [
        (COOKIE, cookie.as_str()),
        (AUTHORIZATION, "Bearer not-a-token"),
    ];
    let refused = ask(&app, Method::GET, "/api/v1/session", &both, None).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
    assert!(refused.headers.get(SET_COOKIE).is_none());
    // A good header beside a cookie that names nobody is the header's request.
    let bearer = format!("Bearer {token}");
    let both = [
        (COOKIE, "__Host-fgbudget_session=never-issued"),
        (AUTHORIZATION, bearer.as_str()),
    ];
    let named = Some(json!({"name": "Cabin"}));
    let made = ask(&app, Method::POST, "/api/v1/budgets", &both, named).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
}

#[tokio::test]
async fn session_cookie_is_ignored_by_the_actual_routes() {
    let app = TestApp::new().await;
    let (token, cookie) = browser(&app).await;
    let carried = [(COOKIE, cookie.as_str()), MARKER, OWN_ORIGIN];
    for path in ["/account/validate", "/sync/list-user-files"] {
        let refused = ask(&app, Method::GET, path, &carried, None).await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(refused.body, TOKEN_NOT_FOUND, "{path}");
        assert!(refused.headers.get(SET_COOKIE).is_none(), "{path}");
        let named = app.get(path, Some(&token)).await;
        assert_eq!(named.status, StatusCode::OK, "{path}: {}", named.body);
    }
    // The token as a cookie value under the header's name is no header either.
    let odd = format!("x-actual-token={token}");
    let odd = [(COOKIE, odd.as_str())];
    let refused = ask(&app, Method::GET, "/account/validate", &odd, None).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn session_cookie_route_refuses_a_bad_token_and_sets_nothing() {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    for bad in ["not-a-token", "fgb_0000000000000000"] {
        let refused = trade(&app, bad).await;
        assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{bad}");
        assert_eq!(code(&refused), "unauthenticated", "{bad}");
        assert!(refused.headers.get(SET_COOKIE).is_none(), "{bad}");
    }
    let path = "/api/v1/session/cookie";
    let nothing = ask(&app, Method::POST, path, &[MARKER, OWN_ORIGIN], None).await;
    assert_eq!(nothing.status, StatusCode::UNAUTHORIZED, "{}", nothing.body);
    assert!(nothing.headers.get(SET_COOKIE).is_none());

    // A good token from anywhere but the server's own page gets no cookie either.
    let bearer = format!("Bearer {token}");
    let bearer = (AUTHORIZATION, bearer.as_str());
    let evil = ("origin", "https://evil.example.test");
    for headers in [vec![bearer], vec![bearer, MARKER, evil]] {
        let refused = ask(&app, Method::POST, path, &headers, None).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
        assert!(refused.headers.get(SET_COOKIE).is_none());
    }
    // The token in a body or in the cookie it would set is not the route's input.
    let in_cookie = format!("__Host-fgbudget_session={token}");
    let in_cookie = [(COOKIE, in_cookie.as_str()), MARKER, OWN_ORIGIN];
    let refused = ask(&app, Method::POST, path, &in_cookie, None).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
    assert!(refused.headers.get(SET_COOKIE).is_none());
    let in_body = Some(json!({ "token": token }));
    let refused = ask(&app, Method::POST, path, &[MARKER, OWN_ORIGIN], in_body).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED, "{}", refused.body);
    assert!(refused.headers.get(SET_COOKIE).is_none());
    // Only a POST: the path answers nothing else.
    let get = ask(&app, Method::GET, path, &[bearer, MARKER, OWN_ORIGIN], None).await;
    assert_eq!(get.status, StatusCode::NOT_FOUND, "{}", get.body);
}

#[tokio::test]
async fn session_cookie_holding_a_read_only_key_still_writes_nothing() {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let key = app.key(&token, true).await;
    let traded = trade(&app, &key).await;
    assert_eq!(traded.status, StatusCode::NO_CONTENT, "{}", traded.body);
    let cookie = sent_back(&traded);
    let read = [(COOKIE, cookie.as_str())];
    let session = ask(&app, Method::GET, "/api/v1/session", &read, None).await;
    assert_eq!(
        session.json()["data"]["can_write"],
        false,
        "{}",
        session.body
    );
    let refused = write(&app, &cookie, &[MARKER, OWN_ORIGIN]).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN, "{}", refused.body);
    assert!(refused.body.contains("read-only"), "{}", refused.body);
    assert_eq!(budgets(&app, &token).await, json!([]));
}
