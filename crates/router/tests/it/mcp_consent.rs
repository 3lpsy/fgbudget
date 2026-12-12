//! A CLI, browser and confidential provider use independent S256 verifiers and credentials.

use crate::support;
use crate::support::{PUBLIC_URL, Reply, TestApp, ada};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{Duration, Utc};
use serde_json::{Value, json};
use url::{Url, form_urlencoded};

const CLIENT: &str = "budget-cli";
const CALLBACK: &str = "http://127.0.0.1:19876/callback";
const RESOURCE: &str = "https://budget.example.test/mcp";
const VERIFIER: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const SCOPE: &str = "fgbudget.read fgbudget.write offline_access";

fn encode(fields: &[(&str, &str)]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().copied())
        .finish()
}
async fn form(
    app: &TestApp,
    path: &str,
    fields: &[(&str, &str)],
    browser: Option<(&str, &str)>,
) -> Reply {
    let mut request =
        Request::post(path).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some((cookie, origin)) = browser {
        request = request
            .header(header::COOKIE, cookie)
            .header(header::ORIGIN, origin);
    }
    app.send(request.body(Body::from(encode(fields))).unwrap())
        .await
}
fn location(reply: &Reply) -> &str {
    assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
    reply.headers[header::LOCATION].to_str().unwrap()
}
fn param(url: &Url, name: &str) -> String {
    url.query_pairs()
        .find(|(k, _)| k == name)
        .unwrap()
        .1
        .into_owned()
}
struct Browser {
    cookie: String,
    csrf: String,
}
impl Browser {
    async fn start(app: &TestApp, write_role: bool) -> Self {
        Self::start_at(app, write_role, "/mcp/oauth/authorize").await
    }
    async fn start_at(app: &TestApp, write_role: bool, authorize: &str) -> Self {
        let rights = if write_role {
            "openid profile email fgbudget.read fgbudget.write"
        } else {
            "openid profile email fgbudget.read"
        };
        let (browser, page) = Self::open(app, authorize, SCOPE, rights).await;
        assert_eq!(page.contains("Read + Write"), write_role);
        browser
    }
    /// The client asks `scope`, ada signs in upstream holding `rights`: the consent page.
    async fn open(app: &TestApp, authorize: &str, scope: &str, rights: &str) -> (Self, String) {
        Self::open_client(app, authorize, scope, rights, CLIENT, CALLBACK).await
    }
    async fn open_client(
        app: &TestApp,
        authorize: &str,
        scope: &str,
        rights: &str,
        client: &str,
        callback: &str,
    ) -> (Self, String) {
        let challenge = fgbudget_oidc::challenge(VERIFIER);
        let request = encode(&[
            ("response_type", "code"),
            ("client_id", client),
            ("state", "client-state"),
            ("redirect_uri", callback),
            ("resource", RESOURCE),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
            ("scope", scope),
        ]);
        let reply = app.get(&format!("{authorize}?{request}"), None).await;
        let auth = Url::parse(location(&reply)).unwrap();
        let cookie = reply.headers[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        let csrf = param(&auth, "state");
        assert_ne!(csrf, "client-state");
        assert_ne!(param(&auth, "code_challenge"), challenge);
        assert_eq!(param(&auth, "client_id"), support::provider::CONSENT_CLIENT);
        assert_eq!(
            param(&auth, "redirect_uri"),
            support::provider::CONSENT_REDIRECT
        );
        let rights = json!({"active":true,"token_type":"Bearer","iss":app.provider.issuer,"sub":"f3b1","aud":RESOURCE,"exp":(Utc::now()+Duration::hours(2)).timestamp(),"scope":rights});
        let code = app
            .provider
            .sign_in_consent(&param(&auth, "code_challenge"), ada(), rights);
        let query = encode(&[
            ("code", &code),
            ("state", &csrf),
            ("iss", &app.provider.issuer),
        ]);
        let path = format!("/mcp/oauth/upstream?{query}");
        assert_eq!(app.get(&path, None).await.status, StatusCode::BAD_REQUEST);
        let reply = app
            .send(
                Request::get(&path)
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        let path = location(&reply);
        assert_eq!(path, "/mcp/oauth/consent");
        let reply = app
            .send(
                Request::get(path)
                    .header(header::COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        assert!(reply.body.contains("Read Only") && reply.body.contains("90 days"));
        assert_eq!(reply.headers[header::CACHE_CONTROL], "no-store");
        assert_eq!(reply.headers[header::REFERRER_POLICY], "same-origin");
        let destination = Url::parse(callback).unwrap().origin().ascii_serialization();
        assert!(
            reply.headers[header::CONTENT_SECURITY_POLICY]
                .to_str()
                .unwrap()
                .contains(&format!("form-action 'self' {destination};"))
        );
        (Self { cookie, csrf }, reply.body)
    }
    async fn decide(
        &self,
        app: &TestApp,
        action: &str,
        access: &str,
        days: &str,
        origin: &str,
    ) -> Reply {
        form(
            app,
            "/mcp/oauth/consent",
            &[
                ("csrf", &self.csrf),
                ("decision", action),
                ("access", access),
                ("days", days),
            ],
            Some((&self.cookie, origin)),
        )
        .await
    }
    async fn issue(&self, app: &TestApp, permission: &str, days: &str) -> String {
        let reply = self
            .decide(app, "authorize", permission, days, PUBLIC_URL)
            .await;
        let url = Url::parse(location(&reply)).unwrap();
        assert_eq!(reply.headers[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(url.origin().ascii_serialization(), "http://127.0.0.1:19876");
        assert_eq!(param(&url, "iss"), PUBLIC_URL);
        assert_eq!(param(&url, "state"), "client-state");
        param(&url, "code")
    }
}
async fn exchange(app: &TestApp, code: &str, verifier: &str, callback: &str) -> Reply {
    exchange_at(app, "/mcp/oauth/token", code, verifier, callback).await
}
async fn exchange_at(
    app: &TestApp,
    endpoint: &str,
    code: &str,
    verifier: &str,
    callback: &str,
) -> Reply {
    form(
        app,
        endpoint,
        &[
            ("grant_type", "authorization_code"),
            ("client_id", CLIENT),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", callback),
            ("resource", RESOURCE),
        ],
        None,
    )
    .await
}
async fn refresh(app: &TestApp, token: &str) -> Reply {
    form(
        app,
        "/mcp/oauth/token",
        &[
            ("grant_type", "refresh_token"),
            ("client_id", CLIENT),
            ("refresh_token", token),
        ],
        None,
    )
    .await
}
async fn can_read(app: &TestApp, access: &str) -> bool {
    app.mcp_modern(access, "tools/list", json!({})).await.status == StatusCode::OK
}
fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap()
}

#[tokio::test]
async fn origin_fallbacks_complete_the_same_budget_consent_flow() {
    let mut app = TestApp::new().await;
    let metadata = "/.well-known/oauth-protected-resource";
    assert_eq!(app.get(metadata, None).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        exchange_at(&app, "/token", "unused", VERIFIER, CALLBACK)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    app.enable_consent();
    app.sign_in(ada()).await;
    let root = app.get(metadata, None).await.json();
    assert_eq!(
        root,
        app.get("/.well-known/oauth-protected-resource/mcp", None)
            .await
            .json()
    );
    assert_eq!(root["resource"], RESOURCE);
    assert_eq!(root["authorization_servers"], json!([PUBLIC_URL]));

    let browser = Browser::start_at(&app, false, "/authorize").await;
    let code = browser.issue(&app, "read", "1").await;
    let wrong = exchange_at(&app, "/token", &code, "incorrect", CALLBACK).await;
    assert_eq!(wrong.json()["error"], "invalid_grant");
    let tokens = exchange_at(&app, "/token", &code, VERIFIER, CALLBACK)
        .await
        .json();
    assert!(can_read(&app, field(&tokens, "access_token")).await);
}

#[tokio::test]
async fn one_address_cannot_fill_the_pending_sign_ins_for_everyone() {
    let mut app = TestApp::new().await;
    app.enable_consent();
    app.sign_in(ada()).await;
    let challenge = fgbudget_oidc::challenge(VERIFIER);
    let request = encode(&[
        ("response_type", "code"),
        ("client_id", CLIENT),
        ("state", "client-state"),
        ("redirect_uri", CALLBACK),
        ("resource", RESOURCE),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("scope", SCOPE),
    ]);
    // More starts than the server holds pending sign-ins, none signed in to, all from one
    // address: each pushes out that address's oldest instead of being refused.
    for _ in 0..300 {
        let reply = app
            .get(&format!("/mcp/oauth/authorize?{request}"), None)
            .await;
        assert_eq!(reply.status, StatusCode::SEE_OTHER, "{}", reply.body);
    }
    let browser = Browser::start(&app, false).await;
    let code = browser.issue(&app, "read", "1").await;
    let tokens = exchange(&app, &code, VERIFIER, CALLBACK).await.json();
    assert!(can_read(&app, field(&tokens, "access_token")).await);
}

#[tokio::test]
async fn consent_checks_identity_and_pkce_rotates_refresh_and_rejects_reuse() {
    let mut app = TestApp::new().await;
    app.enable_consent();
    let session = app.sign_in(ada()).await;
    let meta = app
        .get("/.well-known/oauth-protected-resource/mcp", None)
        .await
        .json();
    assert_eq!(meta["authorization_servers"], json!([PUBLIC_URL]));
    let browser = Browser::start(&app, true).await;
    assert_eq!(
        browser
            .decide(&app, "authorize", "write", "7", "https://other.example")
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let code = browser.issue(&app, "read", "7").await;
    assert_eq!(
        exchange(&app, &code, "incorrect", CALLBACK).await.json()["error"],
        "invalid_grant"
    );
    assert_eq!(
        exchange(&app, &code, VERIFIER, "http://localhost:19876/callback")
            .await
            .json()["error"],
        "invalid_grant"
    );
    let tokens = exchange(&app, &code, VERIFIER, CALLBACK).await.json();
    assert_eq!(tokens["scope"], "fgbudget.read offline_access", "{tokens}");
    assert!((1..=3600).contains(&tokens["expires_in"].as_i64().unwrap()));
    let bearer = field(&tokens, "access_token");
    assert!(bearer.starts_with("fgma_") && can_read(&app, bearer).await);
    assert!(
        !app.mcp_tools(bearer)
            .await
            .iter()
            .any(|tool| tool == "create_transaction")
    );
    assert!(!can_read(&app, "unsolicited-upstream-token").await);
    let grants = app.api_get("/mcp/grants", &session).await;
    assert_eq!(grants[0]["may_write"], false);
    let start = grants[0]["created_at"].as_i64().unwrap();
    let end = grants[0]["expires_at"].as_i64().unwrap();
    assert_eq!(end - start, Duration::days(7).num_seconds());
    assert!(
        fgbudget_mcp_grants::Presented::load(
            &app.db,
            bearer,
            "access",
            Utc::now() + Duration::days(8)
        )
        .await
        .is_err()
    );
    let old = field(&tokens, "refresh_token");
    let rotated = refresh(&app, old).await.json();
    assert_ne!(old, field(&rotated, "refresh_token"));
    assert!(can_read(&app, field(&rotated, "access_token")).await);
    assert_eq!(
        app.api_get("/mcp/grants", &session).await[0]["expires_at"],
        end
    );
    assert_eq!(refresh(&app, old).await.json()["error"], "invalid_grant");
    assert!(!can_read(&app, field(&rotated, "access_token")).await);
    assert!(!can_read(&app, bearer).await);
    assert_eq!(
        refresh(&app, field(&rotated, "refresh_token")).await.json()["error"],
        "invalid_grant"
    );
}

#[tokio::test]
async fn denial_write_eligibility_and_revocation_are_bound_to_the_signed_in_user() {
    let mut app = TestApp::new().await;
    app.enable_consent();
    let (owner, other, _) = support::three_users(&app).await;
    let browser = Browser::start(&app, false).await;
    assert_eq!(
        browser
            .decide(&app, "authorize", "write", "30", PUBLIC_URL)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let browser = Browser::start(&app, true).await;
    let refused = browser.decide(&app, "deny", "read", "1", PUBLIC_URL).await;
    let url = Url::parse(location(&refused)).unwrap();
    assert_eq!(param(&url, "error"), "access_denied");
    assert!(
        app.api_get("/mcp/grants", &owner)
            .await
            .as_array()
            .unwrap()
            .is_empty()
    );
    let browser = Browser::start(&app, true).await;
    assert_eq!(
        browser
            .decide(&app, "authorize", "read", "365", PUBLIC_URL)
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    let browser = Browser::start(&app, true).await;
    let code = browser.issue(&app, "write", "90").await;
    let tokens = exchange(&app, &code, VERIFIER, CALLBACK).await.json();
    assert_eq!(tokens["scope"], SCOPE);
    let bearer = field(&tokens, "access_token");
    assert!(can_read(&app, bearer).await);
    assert!(
        app.mcp_tools(bearer)
            .await
            .iter()
            .any(|tool| tool == "create_transaction")
    );
    assert!(
        !app.mcp_tools(bearer)
            .await
            .iter()
            .any(|name| name == "create_payee")
    );
    let grants = app.api_get("/mcp/grants", &owner).await;
    let path = format!("/mcp/grants/{}", field(&grants[0], "id"));
    assert_eq!(
        app.api(Method::DELETE, &path, Some(&other), None)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert!(can_read(&app, bearer).await);
    assert!(
        app.api(Method::DELETE, &path, Some(&owner), None)
            .await
            .status
            .is_success()
    );
    assert!(!can_read(&app, bearer).await);
    assert_eq!(
        refresh(&app, field(&tokens, "refresh_token")).await.json()["error"],
        "invalid_grant"
    );
}

#[tokio::test]
async fn replaying_a_redeemed_code_revokes_its_tokens() {
    let mut app = TestApp::new().await;
    app.enable_consent();
    app.sign_in(ada()).await;
    let browser = Browser::start(&app, false).await;
    assert_eq!(
        browser
            .decide(&app, "authorize", "read", "1", "null")
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    let code = browser.issue(&app, "read", "1").await;
    let tokens = exchange(&app, &code, VERIFIER, CALLBACK).await.json();
    assert!(can_read(&app, field(&tokens, "access_token")).await);
    assert_eq!(
        exchange(&app, &code, VERIFIER, CALLBACK).await.json()["error"],
        "invalid_grant"
    );
    assert!(!can_read(&app, field(&tokens, "access_token")).await);
}

#[tokio::test]
async fn settings_show_effective_mcp_policy_without_exposing_credentials() {
    let mut app = TestApp::new().await;
    let session = app.sign_in(ada()).await;
    let path = "/mcp/policy";
    assert_eq!(
        app.get("/api/v1/mcp/policy", None).await.status,
        StatusCode::UNAUTHORIZED
    );
    let disabled = json!({
        "enabled": false, "endpoint_path": "/mcp", "api_keys": false,
        "oauth": false, "consent": false, "allow_proposals": false, "allow_writes": false,
        "can_manage_grants": true,
    });
    assert_eq!(app.api_get(path, &session).await, disabled);
    let mut keys_only = support::mcp::on();
    keys_only.allow_writes = true;
    app.set_mcp(keys_only);
    let read = app.key(&session, true).await;
    let mut expected = disabled;
    expected["can_manage_grants"] = json!(false);
    expected["enabled"] = json!(true);
    expected["api_keys"] = json!(true);
    assert_eq!(app.api_get(path, &read).await, expected);
    app.enable_consent();
    expected["oauth"] = json!(true);
    expected["consent"] = json!(true);
    expected["allow_writes"] = json!(true);
    assert_eq!(app.api_get(path, &read).await, expected);
    assert_eq!(
        app.api(Method::GET, "/mcp/grants", Some(&read), None)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn budget_write_consent_exposes_and_applies_budget_tools_on_mcp() {
    let mut app = TestApp::new().await;
    app.enable_consent();
    let session = app.sign_in(ada()).await;
    let budget = support::api::HOME;
    app.uploaded(&session, budget).await;
    let browser = Browser::start(&app, true).await;
    let code = browser.issue(&app, "budget_write", "1").await;
    let tokens = exchange(&app, &code, VERIFIER, CALLBACK).await.json();
    let bearer = field(&tokens, "access_token");
    assert!(
        app.mcp_tools(bearer)
            .await
            .iter()
            .any(|name| name == "create_payee")
    );
    let created = app
        .mcp_done(
            bearer,
            "create_payee",
            json!({"budget":budget,"data":{"name":"Test groceries"}}),
        )
        .await;
    assert!(created["id"].is_string(), "{created}");
    assert_eq!(
        app.api_get("/mcp/grants", &session).await[0]["budget_writes"],
        true
    );
}

#[tokio::test]
async fn propose_consent_files_proposals_with_direct_writes_off_and_never_writes() {
    let mut app = TestApp::new().await;
    app.set_proposals(support::proposals::on());
    app.enable_consent_with(false);
    let session = app.sign_in(ada()).await;
    let authorize = "/mcp/oauth/authorize";
    let scope = "fgbudget.read offline_access";
    let reader = "openid profile email fgbudget.read";
    let (browser, page) = Browser::open(&app, authorize, scope, reader).await;
    assert!(
        !page.contains("Read + Propose"),
        "not offered without the role"
    );
    let refused = browser
        .decide(&app, "authorize", "propose", "1", PUBLIC_URL)
        .await;
    assert_eq!(
        refused.status,
        StatusCode::FORBIDDEN,
        "no propose role upstream"
    );
    let proposer = "openid profile email fgbudget.read fgbudget.propose";
    let (browser, page) = Browser::open(&app, authorize, scope, proposer).await;
    assert!(page.contains("Read + Propose") && !page.contains("Read + Write"));
    let code = browser.issue(&app, "propose", "1").await;
    let tokens = exchange(&app, &code, VERIFIER, CALLBACK).await.json();
    assert_eq!(tokens["scope"], "fgbudget.read offline_access", "{tokens}");
    let tools = app.mcp_tools(field(&tokens, "access_token")).await;
    assert!(
        tools.iter().any(|name| name == "propose_set_category"),
        "{tools:?}"
    );
    assert!(
        !tools.iter().any(|name| name == "create_payee"),
        "{tools:?}"
    );
    assert_eq!(
        app.api_get("/mcp/grants", &session).await[0]["may_write"],
        false
    );
}

#[tokio::test]
async fn propose_is_neither_offered_nor_accepted_while_mcp_proposals_are_off() {
    let mut app = TestApp::new().await;
    app.set_proposals(support::proposals::on());
    app.enable_consent_switches(true, false);
    app.sign_in(ada()).await;
    let proposer = "openid profile email fgbudget.read fgbudget.write fgbudget.propose";
    let (browser, page) = Browser::open(&app, "/mcp/oauth/authorize", SCOPE, proposer).await;
    assert!(page.contains("Read + Write") && !page.contains("Read + Propose"));
    let forged = browser
        .decide(&app, "authorize", "propose", "1", PUBLIC_URL)
        .await;
    assert_eq!(forged.status, StatusCode::BAD_REQUEST, "{}", forged.body);
}

#[tokio::test]
async fn with_direct_writes_on_the_page_offers_each_choice_the_person_holds() {
    let mut app = TestApp::new().await;
    app.set_proposals(support::proposals::on());
    app.enable_consent();
    app.sign_in(ada()).await;
    let all = "openid profile email fgbudget.read fgbudget.write fgbudget.propose";
    let (_, page) = Browser::open(&app, "/mcp/oauth/authorize", SCOPE, all).await;
    let order = ["Read Only", "Read + Propose", "Read + Write"].map(|name| page.find(name));
    assert!(order.iter().all(Option::is_some), "{page}");
    assert!(order.is_sorted(), "{order:?}");
    assert!(
        page.contains(r#"value="read" checked"#),
        "least access is the default"
    );
}

#[tokio::test]
async fn https_client_authorizes_and_redeems_only_with_its_registered_identity() {
    const REMOTE: &str = "remote-cli";
    const RETURN: &str = "https://client.example/callback";
    let mut app = TestApp::new().await;
    app.enable_consent();
    app.sign_in(ada()).await;
    let authorize = "/mcp/oauth/authorize";
    let challenge = fgbudget_oidc::challenge(VERIFIER);
    for (client, redirect) in [
        (CLIENT, RETURN),
        (REMOTE, CALLBACK),
        (REMOTE, "https://client.example/other"),
    ] {
        let query = encode(&[
            ("response_type", "code"),
            ("client_id", client),
            ("redirect_uri", redirect),
            ("resource", RESOURCE),
            ("state", "client-state"),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
        ]);
        assert_eq!(
            app.get(&format!("{authorize}?{query}"), None).await.status,
            StatusCode::BAD_REQUEST
        );
    }
    let (browser, page) = Browser::open_client(
        &app,
        authorize,
        SCOPE,
        "openid profile email fgbudget.read",
        REMOTE,
        RETURN,
    )
    .await;
    assert!(page.contains("Authorize remote-cli"));
    let result = browser
        .decide(&app, "authorize", "read", "1", PUBLIC_URL)
        .await;
    let redirect = Url::parse(location(&result)).unwrap();
    assert_eq!(redirect.as_str().split('?').next(), Some(RETURN));
    assert_eq!(param(&redirect, "state"), "client-state");
    let code = param(&redirect, "code");
    assert_eq!(
        exchange(&app, &code, VERIFIER, RETURN).await.json()["error"],
        "invalid_grant"
    );
    let tokens = form(
        &app,
        "/mcp/oauth/token",
        &[
            ("grant_type", "authorization_code"),
            ("client_id", REMOTE),
            ("code", &code),
            ("code_verifier", VERIFIER),
            ("redirect_uri", RETURN),
            ("resource", RESOURCE),
        ],
        None,
    )
    .await
    .json();
    let bearer = field(&tokens, "access_token");
    assert!(can_read(&app, bearer).await);
    assert_eq!(
        refresh(&app, field(&tokens, "refresh_token")).await.json()["error"],
        "invalid_grant"
    );
    let renewed = form(
        &app,
        "/mcp/oauth/token",
        &[
            ("grant_type", "refresh_token"),
            ("client_id", REMOTE),
            ("refresh_token", field(&tokens, "refresh_token")),
        ],
        None,
    )
    .await
    .json();
    let bearer = field(&renewed, "access_token");
    assert!(can_read(&app, bearer).await);
    let revoke = form(
        &app,
        "/mcp/oauth/revoke",
        &[("client_id", REMOTE), ("token", bearer)],
        None,
    )
    .await;
    assert_eq!(revoke.status, StatusCode::OK);
    assert!(!can_read(&app, bearer).await);
}
