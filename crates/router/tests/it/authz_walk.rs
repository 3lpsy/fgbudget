//! Who may reach what, asked of every route the router serves: a stranger to a budget, a
//! `BASIC` user, a key that only reads and credentials that ended. Everyone is invented.

use crate::support;
use crate::support::api::HOME;
use crate::support::bridge::worker;
use crate::support::budget::{NODE_A, account_named, budget_zip, sync_request, timestamp};
use crate::support::{TestApp, three_users};
use axum::body::Body;
use axum::http::header::CONTENT_TYPE;
use axum::http::{Method, Request, StatusCode};
use chrono::{Duration, Utc};
use fgbudget_auth::hash_secret;
use fgbudget_bridge_fixtures::{FakeBank, FakeModel};
use fgbudget_extractors::Access;
use fgbudget_orm::session::AuthMethod;
use fgbudget_queries::{NewSession, insert_session};
use fgbudget_route_table::{Protocol, Route};
use fgbudget_router::routes;
use serde_json::{Value, json};

/// Cy's own budget.
const OTHER: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c61";
/// Shaped like a budget's id and nobody's.
const MISSING: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c62";
/// The name of bo's budget, which only he should ever read.
const PRIVATE: &str = "Bo Lantern Ledger";
const ROW: &str = "7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c71";
const READ_ONLY: &str = r#"{"status":"error","reason":"forbidden","details":"api-key-read-only"}"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    Public,
    /// Acts on the caller's own things, or shows what every signed-in user may see.
    Caller,
    /// Ends the caller's own session.
    SignOut,
    /// For server admins.
    Admin,
    /// An Actual route that names its file in a header, a query or its body.
    File,
    /// A route of a budget, named with `?budget=`.
    Budget,
}

/// What each route promises. One this does not name is held to the strictest rule of its
/// protocol, so a new route is walked before anyone adds it here. The public set is pinned
/// by `every_route_that_is_not_public_refuses_a_request_without_a_token`.
fn rule(route: &Route) -> Rule {
    if route.access.is_none() {
        return Rule::Public;
    }
    let is_get = route.method == Method::GET;
    match (route.protocol, route.path) {
        (Protocol::Actual, "/account/validate" | "/sync/list-user-files") => Rule::Caller,
        (Protocol::Actual, "/admin/users") if is_get => Rule::Caller,
        (
            Protocol::Actual,
            "/admin/users" | "/account/change-password" | "/openid/enable" | "/openid/disable",
        ) => Rule::Admin,
        (Protocol::Actual, _) => Rule::File,
        (Protocol::Api, "/sign-out") => Rule::SignOut,
        (Protocol::Api, "/logs" | "/logs/page" | "/server-config") => Rule::Admin,
        (
            Protocol::Api,
            "/session"
            | "/budgets"
            | "/status"
            | "/rum-config"
            | "/categorizer"
            | "/assistant"
            | "/proposal-settings"
            | "/recurring-settings",
        ) => Rule::Caller,
        (Protocol::Api, path)
            if path.starts_with("/api-keys")
                || path.starts_with("/notices")
                || path == "/mcp/policy"
                || path.starts_with("/mcp/grants") =>
        {
            Rule::Caller
        }
        (Protocol::Api, _) => Rule::Budget,
        // A key reads only the budgets its user may open; the `mcp_*` tests walk the tools.
        (Protocol::Mcp, _) => Rule::Caller,
    }
}

fn filled(route: &Route) -> String {
    let path = route
        .path
        .replace("{month}", "2026-11")
        .replace("{api_key}", "1")
        .replace("{notice}", "1")
        .replace("{index}", "0")
        .replace("{category_id}", "nothing")
        .replace("{external_id}", "nothing")
        .replace("{id}", "nothing");
    match route.protocol {
        Protocol::Actual | Protocol::Mcp => path,
        Protocol::Api => format!("/api/v1{path}"),
    }
}

struct Got {
    status: StatusCode,
    body: String,
}

impl Got {
    fn of(reply: support::RawReply) -> Self {
        Self {
            status: reply.status,
            body: String::from_utf8_lossy(&reply.body).into_owned(),
        }
    }
}

/// One request of a walk: the credential where both protocols read it, bo's file in the
/// header Actual routes read, and a JSON body on every method that takes one.
async fn ask(app: &TestApp, route: &Route, credential: &str, query: &str, body: &Value) -> Got {
    let mut request = Request::builder()
        .method(route.method.clone())
        .uri(format!("{}{query}", filled(route)))
        .header("x-actual-token", credential)
        .header("x-actual-file-id", HOME);
    let body = if route.method == Method::GET {
        Body::empty()
    } else {
        request = request.header(CONTENT_TYPE, "application/json");
        let body = if route.path == "/server-config" {
            json!({"data":{"revision":0,"changes":{"FGBUDGET_INBOX_AUTO_APPLY":"true"}}})
        } else {
            body.clone()
        };
        Body::from(body.to_string())
    };
    Got::of(app.send_raw(request.body(body).unwrap()).await)
}

/// The same aimed at bo's file. The two routes that take a raw body get a real one, so a
/// refusal is about who asks and not about what was sent.
async fn ask_of_file(
    app: &TestApp,
    route: &Route,
    credential: &str,
    group: &str,
    body: &Value,
) -> Got {
    match route.path {
        "/sync/sync" => {
            let message = account_named(&timestamp(1, NODE_A), ROW, "Taken");
            let request = sync_request(HOME, group, vec![message]);
            Got::of(app.sync(credential, &request).await)
        }
        "/sync/upload-user-file" => {
            let zip = budget_zip().await;
            Got::of(
                app.upload(credential, HOME, "Taken", Some(group), zip)
                    .await,
            )
        }
        _ => ask(app, route, credential, &format!("?fileId={HOME}"), body).await,
    }
}

/// Bo's budget under its private name, and its group.
async fn private_budget(app: &TestApp, bo: &str) -> String {
    let upload = app.upload(bo, HOME, PRIVATE, None, budget_zip().await);
    let upload = upload.await;
    assert_eq!(upload.status, StatusCode::OK, "{}", upload.text());
    upload.json()["groupId"].as_str().unwrap().to_owned()
}

async fn checking(app: &TestApp, token: &str, budget: &str) -> String {
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let path = format!("/accounts?budget={budget}");
    let made = app.api_made(&path, token, data);
    made.await["id"].as_str().unwrap().to_owned()
}

/// A body every JSON route can read its own fields from: bo's file to take, a user to make.
fn hostile_body(target_user: &str, new_owner: &str) -> Value {
    json!({
        "fileId": HOME, "userId": new_owner, "newUserId": new_owner, "name": "Taken",
        "id": target_user, "ids": [target_user], "userName": "dee", "displayName": "Dee",
        "role": "ADMIN", "enabled": true, "data": {"name": "Taken"},
    })
}

/// Bo's budget and the server's users are as they were before a walk.
async fn assert_untouched(app: &TestApp, ada: &str, bo: &str, account: &str, case: &str) {
    let files = app.get("/sync/list-user-files", Some(bo)).await.json();
    let files = files["data"].as_array().unwrap().clone();
    assert_eq!(files.len(), 1, "{case}: {files:?}");
    assert_eq!(files[0]["fileId"], HOME, "{case}");
    assert_eq!(files[0]["name"], PRIVATE, "{case}");
    assert_eq!(files[0]["owner"], app.user_id(bo).await.as_str(), "{case}");
    let with_access = files[0]["usersWithAccess"].as_array().unwrap();
    let names: Vec<&Value> = with_access.iter().map(|user| &user["userName"]).collect();
    assert_eq!(names, [&json!("bo")], "{case}");

    let accounts = app.api_get(&format!("/accounts?budget={HOME}"), bo).await;
    let accounts = accounts.as_array().unwrap();
    assert_eq!(accounts.len(), 1, "{case}: {accounts:?}");
    assert_eq!(accounts[0]["id"], account, "{case}");
    assert_eq!(accounts[0]["name"], "Checking", "{case}");

    let users = app.get("/admin/users", Some(ada)).await.json();
    let users = users.as_array().unwrap().iter();
    let mut users: Vec<String> = users
        .map(|user| format!("{} {}", user["userName"], user["role"]))
        .collect();
    users.sort();
    let expected = [r#""ada" "ADMIN""#, r#""bo" "BASIC""#, r#""cy" "BASIC""#];
    assert_eq!(users, expected, "{case}");
}

#[tokio::test]
async fn authz_walk_a_stranger_reaches_no_budget_no_file_and_no_admin_route() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    let group = private_budget(&app, &bo).await;
    app.uploaded(&cy, OTHER).await;
    let account = checking(&app, &bo, HOME).await;
    let bo_key = app.key(&bo, false).await;
    let (bo_id, cy_id) = (app.user_id(&bo).await, app.user_id(&cy).await);
    let body = hostile_body(&bo_id, &cy_id);
    let private = [group.as_str(), PRIVATE, account.as_str()];
    let mut walked = [0_usize; 4];

    for route in routes() {
        let label = format!("{} {}", route.method, route.path);
        let got = match rule(&route) {
            Rule::Public | Rule::SignOut => continue,
            Rule::Budget => {
                walked[0] += 1;
                let got = ask(&app, &route, &cy, &format!("?budget={HOME}"), &body).await;
                assert_eq!(
                    got.status,
                    StatusCode::NOT_FOUND,
                    "budget {label}: {}",
                    got.body
                );
                // A budget that is not hers answers as one that does not exist.
                let none = ask(&app, &route, &cy, &format!("?budget={MISSING}"), &body).await;
                assert_eq!(got.body, none.body, "existence {label}");
                got
            }
            Rule::File => {
                walked[1] += 1;
                let got = ask_of_file(&app, &route, &cy, &group, &body).await;
                let refused = [
                    StatusCode::BAD_REQUEST,
                    StatusCode::FORBIDDEN,
                    StatusCode::NOT_FOUND,
                ];
                assert!(
                    refused.contains(&got.status),
                    "file {label}: {} {}",
                    got.status,
                    got.body
                );
                got
            }
            Rule::Admin => {
                walked[2] += 1;
                let got = ask(&app, &route, &cy, "", &body).await;
                assert_eq!(
                    got.status,
                    StatusCode::FORBIDDEN,
                    "admin {label}: {}",
                    got.body
                );
                got
            }
            Rule::Caller => {
                walked[3] += 1;
                let got = ask(&app, &route, &cy, "", &body).await;
                assert!(
                    !got.status.is_server_error(),
                    "caller {label}: {}",
                    got.body
                );
                got
            }
        };
        for secret in private {
            assert!(!got.body.contains(secret), "leak {label}: {}", got.body);
        }
    }
    // Every kind of route was walked, not a table someone emptied.
    let [budget, file, admin, caller] = walked;
    assert!(
        budget >= 45 && file >= 13,
        "{budget} budget routes, {file} file routes"
    );
    assert!(
        admin >= 7 && caller >= 14,
        "{admin} admin routes, {caller} caller routes"
    );

    assert_untouched(&app, &ada, &bo, &account, "after the stranger").await;
    // Bo's key, whose id she named, still signs him in.
    let session = app.api_get("/session", &bo_key).await;
    assert_eq!(session["user"]["id"], bo_id.as_str());
    // An id of his budget names nothing in hers.
    let renamed = Some(json!({"name": "Taken"}));
    let path = format!("/accounts/{account}?budget={OTHER}");
    let reply = app.api(Method::PATCH, &path, Some(&cy), renamed).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND, "{}", reply.body);
}

#[tokio::test]
async fn authz_walk_a_read_only_key_of_an_admin_writes_through_no_route() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    let group = private_budget(&app, &bo).await;
    let account = checking(&app, &bo, HOME).await;
    let key = app.key(&ada, true).await;
    let body = hostile_body(&app.user_id(&bo).await, &app.user_id(&cy).await);
    let mut walked = 0;

    for route in routes() {
        if route.access != Some(Access::Write) {
            continue;
        }
        walked += 1;
        let label = format!("{} {}", route.method, route.path);
        // An admin reaches every budget, so only the key's kind stands in the way.
        let got = match route.protocol {
            Protocol::Actual => ask_of_file(&app, &route, &key, &group, &body).await,
            Protocol::Api => ask(&app, &route, &key, &format!("?budget={HOME}"), &body).await,
            Protocol::Mcp => continue,
        };
        assert_eq!(
            got.status,
            StatusCode::FORBIDDEN,
            "read-only {label}: {}",
            got.body
        );
        match route.protocol {
            Protocol::Actual => assert_eq!(got.body, READ_ONLY, "wording {label}"),
            Protocol::Api => {
                let errors = serde_json::from_str::<Value>(&got.body).unwrap()["errors"].take();
                let first = errors.as_object().unwrap().values().next().unwrap().clone();
                assert_eq!(first[0]["code"], "unauthorized", "code {label}");
            }
            Protocol::Mcp => {}
        }
    }
    assert!(walked >= 50, "{walked} writing routes");
    assert_untouched(&app, &ada, &bo, &account, "after the read-only key").await;
}

#[tokio::test]
async fn authz_walk_a_credential_that_ended_opens_no_route() {
    let mut app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    private_budget(&app, &bo).await;
    let (bo_id, cy_id) = (app.user_id(&bo).await, app.user_id(&cy).await);
    let now = Utc::now();

    let expired = NewSession {
        token_hash: hash_secret("expired-walk-token"),
        user_id: bo_id.clone(),
        expires_at: Some(now - Duration::seconds(1)),
        auth_method: AuthMethod::Openid,
    };
    insert_session(&app.db, expired, now).await.unwrap();

    let signed_out = app
        .sign_in(json!({"sub": "77aa", "preferred_username": "bo"}))
        .await;
    let out = app.api(Method::POST, "/sign-out", Some(&signed_out), None);
    assert_eq!(out.await.status, StatusCode::OK, "sign-out");

    let revoked = app.key(&bo, false).await;
    let keys = app.api_get("/api-keys", &bo).await;
    let path = format!("/api-keys/{}", keys[0]["id"]);
    let gone = app.api(Method::DELETE, &path, Some(&bo), None).await;
    assert_eq!(gone.status, StatusCode::OK, "revoke: {}", gone.body);

    let disabled_key = app.key(&cy, false).await;
    let off = json!({"id": cy_id, "userName": "cy", "displayName": "Cy", "role": "BASIC", "enabled": false});
    let off = app
        .json(Method::PATCH, "/admin/users", Some(&ada), off)
        .await;
    assert_eq!(off.status, StatusCode::OK, "disable: {}", off.body);

    let ended = [
        ("never issued", "never-issued-walk-token"),
        ("expired session", "expired-walk-token"),
        ("signed-out session", signed_out.as_str()),
        ("revoked key", revoked.as_str()),
        ("session of a disabled user", cy.as_str()),
        ("key of a disabled user", disabled_key.as_str()),
    ];
    let body = hostile_body(&bo_id, &cy_id);
    for (case, credential) in ended {
        let mut walked = 0;
        for route in routes() {
            if rule(&route) == Rule::Public {
                continue;
            }
            // A new process, as far as the count of failed keys from one address goes.
            if walked % 40 == 0 {
                app.restart();
            }
            walked += 1;
            let label = format!("{case}: {} {}", route.method, route.path);
            let query = format!("?budget={HOME}&fileId={HOME}");
            let got = ask(&app, &route, credential, &query, &body).await;
            assert_eq!(
                got.status,
                StatusCode::UNAUTHORIZED,
                "{label}: {}",
                got.body
            );
            assert!(!got.body.contains(PRIVATE), "leak {label}");
        }
        assert!(walked >= 75, "{case}: {walked} routes");
    }
    // The ones that did not end still work.
    assert_eq!(
        app.api_get("/session", &bo).await["user"]["id"],
        bo_id.as_str()
    );
}

#[tokio::test]
async fn authz_cross_budget_a_bank_connection_or_inbox_item_of_another_budget_is_not_found() {
    let mut app = TestApp::new().await;
    let (_ada, bo, cy) = three_users(&app).await;
    private_budget(&app, &bo).await;
    app.uploaded(&cy, OTHER).await;
    let (bank, model) = (FakeBank::start().await, FakeModel::start().await);
    let bridge = worker(&app, true, Some(&model));
    app.set_bridge(bridge.clone());
    let home = |path: &str| format!("{path}?budget={HOME}");
    let other = |path: &str| format!("{path}?budget={OTHER}");
    let id = |value: Value| value["id"].as_str().unwrap().to_owned();

    // Bo's budget: a bank connection, and an inbox item with a suggestion sure enough to accept.
    let account = checking(&app, &bo, HOME).await;
    let group = json!({"name": "Food"});
    let group = id(app.api_made(&home("/category-groups"), &bo, group).await);
    let food = json!({"group_id": group, "name": "Groceries"});
    let food = id(app.api_made(&home("/categories"), &bo, food).await);
    let token = json!({ "setup_token": bank.token() });
    let connection = id(app.api_made(&home("/bank-connections"), &bo, token).await);
    model.reply(
        "category_choice",
        json!({"category": food, "confidence": 92, "reason": "Looks like it"}),
    );
    let yesterday = (Utc::now() - Duration::days(1)).date_naive();
    let entered = json!({
        "date": yesterday.format("%Y-%m-%d").to_string(), "account_id": account,
        "payee_name": "Pelican Grocery", "category_id": null, "amount": -1234, "notes": "",
        "cleared": false, "transfer_account_id": null, "splits": [],
    });
    app.api_made(&home("/transactions"), &bo, entered).await;
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    let inbox = app.api_get(&home("/inbox"), &bo).await;
    assert_eq!(
        inbox["items"][0]["suggestion"]["confidence"], "high",
        "{inbox}"
    );
    let item = id(inbox["items"][0].clone());

    // Cy owns her budget, so she passes every check but the one on whose the thing is.
    let hers = checking(&app, &cy, OTHER).await;
    let one = format!("/bank-connections/{connection}");
    let link = json!({"account_id": hers, "external_name": "Everyday Checking"});
    let answer = json!({"action": "categorize", "category_id": food, "always": false});
    let range = json!({"from": yesterday.to_string(), "to": yesterday.to_string()});
    let attempts = [
        (
            Method::POST,
            format!("{one}/reconnect"),
            Some(json!({ "setup_token": bank.token() })),
        ),
        (Method::GET, format!("{one}/accounts"), None),
        (
            Method::POST,
            format!("{one}/sync-range"),
            Some(range.clone()),
        ),
        (Method::POST, format!("{one}/export-range"), Some(range)),
        (Method::PUT, format!("{one}/links/ACT-1"), Some(link)),
        (Method::DELETE, format!("{one}/links/ACT-1"), None),
        (Method::DELETE, one.clone(), None),
        (
            Method::POST,
            format!("/inbox/{item}/resolution"),
            Some(answer),
        ),
    ];
    for (method, path, data) in attempts {
        let label = format!("{method} {path}");
        let reply = app.api(method, &other(&path), Some(&cy), data).await;
        assert_eq!(
            reply.status,
            StatusCode::NOT_FOUND,
            "cross {label}: {}",
            reply.body
        );
    }
    let batch = Some(json!({"ids": [item]}));
    let accepted = app
        .api_ok(Method::POST, &other("/inbox/accept"), &cy, batch)
        .await;
    assert_eq!(accepted["accepted"], 0, "{accepted}");
    let seen = app.api_get(&other("/inbox"), &cy).await;
    assert_eq!(seen["items"], json!([]), "{seen}");
    let seen = app.api_get(&other("/bank-connections"), &cy).await;
    assert_eq!(seen["connections"], json!([]), "{seen}");

    // Bo's connection and his item are as he left them.
    let listed = app.api_get(&home("/bank-connections"), &bo).await;
    assert_eq!(
        listed["connections"][0]["id"],
        connection.as_str(),
        "{listed}"
    );
    assert_eq!(listed["connections"][0]["state"], "ok", "{listed}");
    let inbox = app.api_get(&home("/inbox"), &bo).await;
    assert_eq!(inbox["items"][0]["id"], item.as_str(), "{inbox}");
}
