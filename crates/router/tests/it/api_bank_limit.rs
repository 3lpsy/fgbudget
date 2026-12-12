//! The bridge's daily request limit through the real router: what the linking screen and
//! "sync now" answer once a connection has used its day. Every bank and amount is invented.

use crate::support::TestApp;
use crate::support::api::household;
use crate::support::bridge::worker;
use axum::http::Method;
use chrono::{TimeDelta, Utc};
use fgbudget_bridge_fixtures::{FakeBank, bank_account};
use fgbudget_queries::reserve_bank_requests;
use serde_json::{Value, json};

/// The default `max_daily_requests` of the worker the tests build.
const LIMIT: u32 = 20;

fn wait_of(answer: &Value) -> u64 {
    answer["retry_after_secs"].as_u64().unwrap()
}

#[tokio::test]
async fn bank_limit_the_accounts_list_and_sync_now_answer_waiting_with_retry_after_secs() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bank = FakeBank::start().await;
    app.set_bridge(worker(&app, true, None));
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let checking = app.api_made("/accounts", &token, data).await["id"].clone();
    let data = json!({ "setup_token": bank.token() });
    let made = app.api_made("/bank-connections", &token, data).await;
    let connection = made["id"].as_str().unwrap().to_owned();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "88.00",
        Vec::new(),
    )]);
    let day = (Utc::now() - TimeDelta::days(7)).date_naive();
    let link = json!({
        "account_id": checking, "external_name": "Everyday Checking",
        "sync_start": day.format("%Y-%m-%d").to_string(),
    });
    let link_path = format!("/bank-connections/{connection}/links/ACT-1");
    app.api_ok(Method::PUT, &link_path, &token, Some(link))
        .await;

    // The rest of the connection's day is spent, as that many reads of the bridge would:
    // the claim that linked it was the first.
    let spent = reserve_bank_requests(&app.db, &connection, LIMIT - 1, LIMIT, Utc::now()).await;
    assert_eq!(spent.unwrap(), None);

    let path = format!("/bank-connections/{connection}/accounts");
    let offered = app.api_get(&path, &token).await;
    let wait = wait_of(&offered);
    assert!((86_300..=86_400).contains(&wait), "{offered}");
    assert_eq!(
        offered,
        json!({"enabled": true, "accounts": [], "waiting": true, "retry_after_secs": wait})
    );

    let asked = app
        .api_ok(Method::POST, "/bank-connections/sync", &token, None)
        .await;
    let wait = wait_of(&asked);
    assert!((86_300..=86_400).contains(&wait), "{asked}");
    assert_eq!(asked, json!({"state": "waiting", "retry_after_secs": wait}));

    assert!(bank.queries().is_empty(), "the bridge was asked");
    let listed = app.api_get("/bank-connections", &token).await;
    assert_eq!(listed["connections"][0]["state"], "ok");
    assert_eq!(listed["connections"][0]["last_sync_at"], json!(null));
}
