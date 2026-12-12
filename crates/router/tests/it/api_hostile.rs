//! Input nobody should send, through the real router: every refusal is a 4xx in the API's
//! error envelope, never a 500 and never a bare status. Everything is invented.

use crate::support;
use crate::support::TestApp;
use crate::support::api::household;
use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Method, Request};
use serde_json::{Value, json};

const BIG: i64 = i64::MAX;

/// One request under `/api/v1` with whatever body the case wants, sent as JSON.
struct Case {
    method: Method,
    path: String,
    body: Option<String>,
}

fn get(path: &str) -> Case {
    Case {
        method: Method::GET,
        path: path.to_owned(),
        body: None,
    }
}

fn raw(method: Method, path: &str, body: &str) -> Case {
    Case {
        method,
        path: path.to_owned(),
        body: Some(body.to_owned()),
    }
}

fn data(method: Method, path: &str, data: Value) -> Case {
    raw(method, path, &json!({ "data": data }).to_string())
}

async fn send(app: &TestApp, token: &str, case: Case, is_json: bool) -> support::Reply {
    let mut request = Request::builder()
        .method(case.method)
        .uri(format!("/api/v1{}", case.path))
        .header(AUTHORIZATION, format!("Bearer {token}"));
    if is_json && case.body.is_some() {
        request = request.header(CONTENT_TYPE, "application/json");
    }
    let body = case.body.map_or_else(Body::empty, Body::from);
    app.send(request.body(body).unwrap()).await
}

/// Every case is refused as the caller's mistake, in the envelope.
async fn refuse_all(app: &TestApp, token: &str, cases: Vec<Case>) {
    for case in cases {
        let label = format!("{} {}", case.method, case.path);
        let reply = send(app, token, case, true).await;
        let status = reply.status;
        assert!(status.is_client_error(), "{label}: {status} {}", reply.body);
        let envelope: Value = serde_json::from_str(&reply.body).unwrap_or_default();
        assert!(envelope["data"].is_null(), "{label}: {}", reply.body);
        let errors = envelope["errors"].as_object();
        assert!(
            errors.is_some_and(|e| !e.is_empty()),
            "{label}: {}",
            reply.body
        );
    }
}

async fn checking(app: &TestApp, token: &str) -> String {
    let account = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let made = app.api_made("/accounts", token, account).await;
    made["id"].as_str().unwrap().to_owned()
}

fn entry(account: &str) -> Value {
    json!({
        "date": "2026-03-05", "account_id": account, "payee_name": "Pelican Grocery",
        "category_id": null, "amount": -1234, "notes": "", "cleared": false,
        "transfer_account_id": null, "splits": [],
    })
}

/// The entry with one field replaced.
fn entry_with(account: &str, field: &str, value: Value) -> Case {
    let mut entry = entry(account);
    entry[field] = value;
    data(Method::POST, "/transactions", entry)
}

#[tokio::test]
async fn hostile_bodies_that_are_not_the_envelope_are_refused_in_it() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let valid =
        json!({"name": "Savings", "kind": "savings", "on_budget": true, "starting_balance": 0});
    let post = |body: &str| raw(Method::POST, "/accounts", body);
    let nested = format!(r#"{{"data":{}{}}}"#, "[".repeat(20_000), "]".repeat(20_000));
    let huge = format!(r#"{{"data":{{"name":"{}"}}}}"#, "a".repeat(2 * 1024 * 1024));
    let cases = vec![
        post("{"),
        post(""),
        post("null"),
        post("[]"),
        post(r#""text""#),
        post("{}"),
        post(r#"{"data":null}"#),
        post(r#"{"data":[]}"#),
        post(r#"{"data":"text"}"#),
        post(&json!({"data": valid, "extra": 1}).to_string()),
        post(&json!({"data": valid, "token": 5}).to_string()),
        post(&nested),
        post(&huge),
        post("\u{feff}{\"data\":{}}"),
    ];
    refuse_all(&app, &token, cases).await;

    // A body that would be accepted, sent without saying it is JSON.
    let untyped = data(Method::POST, "/accounts", valid);
    let reply = send(&app, &token, untyped, false).await;
    assert!(reply.status.is_client_error(), "untyped: {}", reply.body);
    assert!(
        reply.json()["errors"].is_object(),
        "untyped: {}",
        reply.body
    );
    // None of them made an account.
    assert_eq!(app.api_get("/accounts", &token).await, json!([]));
}

#[tokio::test]
async fn hostile_transaction_values_are_refused_and_nothing_is_written() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let account = checking(&app, &token).await;
    let with = |field: &str, value: Value| entry_with(&account, field, value);
    let part = |amount: i64| json!({"category_id": null, "amount": amount, "notes": ""});
    let over = entry(&account)
        .to_string()
        .replace("-1234", "9223372036854775808");
    let mut unknown = entry(&account);
    unknown["surprise"] = json!(true);
    let cases = vec![
        with("amount", json!(1.5)),
        with("amount", json!("12")),
        with("amount", json!(BIG)),
        with("amount", json!(i64::MIN)),
        raw(
            Method::POST,
            "/transactions",
            &format!(r#"{{"data":{over}}}"#),
        ),
        with("date", json!("2026-02-30")),
        with("date", json!("1994-12-31")),
        with("date", json!("")),
        with("date", json!("2026-1-1")),
        with("date", json!("99999-01-01")),
        with("date", json!(20_260_305)),
        with("account_id", json!("")),
        with("account_id", json!("nothing")),
        with("account_id", json!("a".repeat(129))),
        with("account_id", json!("a\u{0}b")),
        with("category_id", json!("nothing")),
        with("transfer_account_id", json!("nothing")),
        with("notes", json!("n".repeat(10_001))),
        with("payee_name", json!("p".repeat(256))),
        with("payee_name", json!("two\nlines")),
        with("cleared", json!("yes")),
        with("splits", json!(vec![part(-1); 101])),
        with("splits", json!([part(-1), part(-2)])),
        with("splits", json!([part(BIG), part(BIG)])),
        with("splits", json!([{"amount": -1234, "surprise": 1}])),
        data(Method::POST, "/transactions", unknown),
        data(Method::PUT, "/transactions/nothing", entry(&account)),
    ];
    refuse_all(&app, &token, cases).await;
    let listed = app.api_get("/transactions", &token).await;
    assert_eq!(listed["items"], json!([]), "{listed}");
    // A refused entry left no payee behind either.
    let payees = app.api_get("/payees", &token).await.to_string();
    assert!(!payees.contains("Pelican"), "{payees}");
}

#[tokio::test]
async fn hostile_account_values_are_refused() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let account = checking(&app, &token).await;
    let new = |name: Value, kind: &str, balance: Value| {
        let account =
            json!({"name": name, "kind": kind, "on_budget": true, "starting_balance": balance});
        data(Method::POST, "/accounts", account)
    };
    let one = format!("/accounts/{account}");
    let cases = vec![
        new(json!(""), "checking", json!(0)),
        new(json!("   "), "checking", json!(0)),
        new(json!("n".repeat(65)), "checking", json!(0)),
        new(json!("tab\there"), "checking", json!(0)),
        new(json!(7), "checking", json!(0)),
        new(json!("Savings"), "weird", json!(0)),
        new(json!("Savings"), "savings", json!(BIG)),
        new(json!("Savings"), "savings", json!("0")),
        data(Method::PATCH, &one, json!({"name": ""})),
        data(Method::PATCH, &one, json!({"kind": "weird"})),
        data(Method::PATCH, &one, json!({"on_budget": "no"})),
        data(Method::PATCH, "/accounts/nothing", json!({"name": "Other"})),
        data(
            Method::POST,
            &format!("{one}/reconciliations"),
            json!({"statement_balance": i64::MIN}),
        ),
        data(
            Method::POST,
            &format!("{one}/reconciliations"),
            json!({"statement_balance": 1.5}),
        ),
        data(
            Method::POST,
            &format!("{one}/close"),
            json!({"transfer_account_id": ""}),
        ),
        data(
            Method::POST,
            &format!("{one}/close"),
            json!({"transfer_account_id": account}),
        ),
        data(Method::POST, "/accounts/nothing/reopen", json!({})),
    ];
    refuse_all(&app, &token, cases).await;
    let listed = app.api_get("/accounts", &token).await;
    assert_eq!(listed.as_array().unwrap().len(), 1, "{listed}");
    assert_eq!(listed[0]["name"], "Checking");
}

#[tokio::test]
async fn hostile_months_and_reports_are_refused() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let month = "/months/2026-11";
    let cases = vec![
        get("/months/2026-13"),
        get("/months/0000-01"),
        get("/months/2026-1"),
        get("/months/abcd-ef"),
        get("/months/20261-01"),
        get("/months/9999-12"),
        get("/months/%20"),
        get("/months/2026-11-01"),
        data(
            Method::PATCH,
            &format!("{month}/categories/nothing"),
            json!({"budgeted": -1}),
        ),
        data(
            Method::PATCH,
            &format!("{month}/categories/nothing"),
            json!({"budgeted": BIG}),
        ),
        data(
            Method::PATCH,
            &format!("{month}/categories/nothing"),
            json!({"carryover": 1}),
        ),
        data(
            Method::PATCH,
            "/months/9999-12/categories/nothing",
            json!({"budgeted": 5}),
        ),
        data(
            Method::POST,
            &format!("{month}/moves"),
            json!({"from_category_id": null, "to_category_id": null, "amount": 5}),
        ),
        data(
            Method::POST,
            &format!("{month}/moves"),
            json!({"from_category_id": "nothing", "to_category_id": null, "amount": 0}),
        ),
        data(
            Method::POST,
            &format!("{month}/moves"),
            json!({"from_category_id": "nothing", "to_category_id": null, "amount": BIG}),
        ),
        data(Method::PUT, &format!("{month}/hold"), json!({"amount": 0})),
        data(
            Method::PUT,
            &format!("{month}/hold"),
            json!({"amount": BIG}),
        ),
        data(
            Method::PUT,
            "/savings-goal",
            json!({"group_id": "nothing", "target": 5}),
        ),
        data(
            Method::PUT,
            "/savings-goal",
            json!({"group_id": "nothing", "target": 0}),
        ),
        data(
            Method::PUT,
            "/savings-goal",
            json!({"group_id": "", "target": 5}),
        ),
        get("/reports/spending"),
        get("/reports/spending?from=2026-01"),
        get("/reports/spending?from=2026-02&to=2026-01"),
        get("/reports/spending?from=2020-01&to=2026-01"),
        get("/reports/spending?from=x&to=y"),
        get("/reports/spending?from=2026-01&to=2026-02&surprise=1"),
    ];
    refuse_all(&app, &token, cases).await;
}

// Every month from the budget's first is computed through `to`: year 9999 would be 96000 of them.
#[tokio::test]
async fn hostile_report_of_a_far_year_is_refused_before_anything_is_computed() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let far = "/reports/spending?from=9999-01&to=9999-12";
    refuse_all(&app, &token, vec![get(far)]).await;
    // The furthest month a report still reaches is the furthest a month view does.
    let near = app.api_get("/reports/spending?from=2026-01&to=2026-11", &token);
    assert!(near.await["months"].is_array());
}

#[tokio::test]
async fn hostile_queries_and_path_ids_are_refused() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let long = "a".repeat(129);
    let named = json!({"name": "Other"});
    let cases = vec![
        get("/transactions?size=0"),
        get("/transactions?size=501"),
        get("/transactions?size=-1"),
        get("/transactions?size=abc"),
        get("/transactions?size=4294967296"),
        get("/transactions?after=garbage"),
        get("/transactions?after="),
        get("/transactions?from=2026-02-30"),
        get("/transactions?to=yesterday"),
        get("/transactions?surprise=1"),
        get("/transactions?uncleared=maybe"),
        get(&format!("/transactions?search={}", "s".repeat(201))),
        get(&format!("/transactions?account_id={long}")),
        get("/api-keys?size=0"),
        get("/api-keys?size=1001"),
        get("/api-keys?page=65537"),
        get("/api-keys?size=abc"),
        raw(Method::DELETE, "/api-keys/0", ""),
        raw(Method::DELETE, "/api-keys/-1", ""),
        raw(Method::DELETE, "/api-keys/abc", ""),
        raw(Method::DELETE, "/api-keys/99999999999999999999", ""),
        raw(Method::DELETE, "/api-keys/7", ""),
        data(
            Method::POST,
            "/api-keys",
            json!({"name": "", "read_only": true}),
        ),
        data(Method::POST, "/api-keys", json!({"name": "agent"})),
        raw(Method::POST, "/notices/0/read", ""),
        raw(Method::POST, "/notices/x/dismiss", ""),
        raw(Method::POST, "/notices/7/read", ""),
        get("/notices?severity=bogus"),
        get("/notices?size=1001"),
        get("/notices?surprise=1"),
        get("/logs?level=bogus"),
        get("/logs?size=0"),
        get("/logs?since=-1"),
        data(Method::PATCH, &format!("/accounts/{long}"), named.clone()),
        data(Method::PATCH, "/accounts/%00", named.clone()),
        data(Method::PATCH, "/accounts/%FF", named.clone()),
        data(Method::PUT, &format!("/payees/{long}"), named.clone()),
        data(
            Method::POST,
            "/payees/nothing/merge",
            json!({"payee_ids": []}),
        ),
        data(
            Method::POST,
            "/payees/nothing/merge",
            json!({"payee_ids": vec!["p"; 501]}),
        ),
        raw(Method::DELETE, "/categories/nothing?move_to=", ""),
        data(Method::POST, "/budgets", json!({"name": ""})),
        data(Method::POST, "/budgets", json!({"name": "n".repeat(65)})),
        data(
            Method::POST,
            "/bank-connections",
            json!({"setup_token": ""}),
        ),
        data(
            Method::POST,
            "/inbox/accept",
            json!({"ids": vec!["i"; 201]}),
        ),
        data(
            Method::POST,
            "/inbox/nothing/resolution",
            json!({"action": "explode"}),
        ),
    ];
    refuse_all(&app, &token, cases).await;
}

#[tokio::test]
async fn hostile_methods_and_paths_no_route_takes_are_not_found_in_the_envelope() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let cases = vec![
        // A path that exists, asked with a method it has no route for.
        raw(Method::PUT, "/accounts", "{}"),
        raw(Method::DELETE, "/session", ""),
        raw(Method::PATCH, "/transactions", "{}"),
        raw(Method::POST, "/about", "{}"),
        get("/nothing-here"),
        get("/accounts/nothing/reconciliations/extra"),
    ];
    for case in cases {
        let label = format!("{} {}", case.method, case.path);
        let reply = send(&app, &token, case, true).await;
        assert_eq!(reply.status.as_u16(), 404, "{label}: {}", reply.body);
        let body = reply.json();
        let message = &body["errors"]["id"][0]["message"];
        assert_eq!(*message, "No such endpoint", "{label}: {}", reply.body);
    }
    // Without a credential too: the answer says nothing a stranger could not guess.
    let request = Request::put("/api/v1/accounts")
        .body(Body::empty())
        .unwrap();
    assert_eq!(app.send(request).await.status.as_u16(), 404);
}
