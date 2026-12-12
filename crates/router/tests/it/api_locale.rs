//! A budget's own number and date preferences, set as an Actual client sets them, over the
//! server's `[locale]`: what `GET /locale` answers and how a search reads money.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, keys};
use crate::support::budget::{NODE_A, envelope, sync_request};
use axum::http::Method;
use chrono::{Duration, Utc};
use serde_json::{Value, json};

/// Transactions a search finds.
async fn found(app: &TestApp, token: &str, search: &str) -> usize {
    let page = app
        .api_get(&format!("/transactions?search={search}"), token)
        .await;
    page["items"].as_array().unwrap().len()
}

#[tokio::test]
async fn a_budget_reads_as_its_own_preferences_say_and_as_the_server_says_without_them() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let server = app.api_get("/locale", &token).await;
    assert_eq!(
        keys(&server),
        [
            "currency",
            "currency_symbol",
            "date_format",
            "decimal_places",
            "first_day_of_week",
            "hide_fraction",
            "number_format"
        ]
    );
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(server, about.json()["data"]["locale"]);
    assert_eq!(server["hide_fraction"], false);

    let account = app
        .api_made(
            "/accounts",
            &token,
            json!({"name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0}),
        )
        .await;
    let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();
    let entry = json!({
        "date": today, "account_id": account["id"], "payee_name": "Fernhill Market",
        "category_id": null, "amount": -1250, "notes": "", "cleared": false,
        "transfer_account_id": null, "splits": [],
    });
    app.api_made("/transactions", &token, entry).await;
    // In the server's comma-dot, `12,50` is twelve hundred and fifty.
    assert_eq!(found(&app, &token, "12,50").await, 0);
    assert_eq!(found(&app, &token, "12.50").await, 1);

    // An Actual client's Format settings: rows of `preferences`, each value as text.
    let messages: Vec<_> = [
        ("numberFormat", "dot-comma"),
        ("dateFormat", "dd.MM.yyyy"),
        ("firstDayOfWeekIdx", "1"),
        ("hideFraction", "true"),
        ("defaultCurrencyCode", "EUR"),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (id, value))| {
        let at = Utc::now() + Duration::milliseconds(i64::try_from(index).unwrap());
        let at = format!("{}-0000-{NODE_A}", at.format("%Y-%m-%dT%H:%M:%S%.3fZ"));
        envelope(&at, "preferences", id, "value", &format!("S:{value}"))
    })
    .collect();
    app.synced(&token, &sync_request(HOME, &group, messages))
        .await;
    let own = app.api_get("/locale", &token).await;
    let expected: Value = json!({
        "currency": "USD", "currency_symbol": "$", "decimal_places": 2,
        "number_format": "dot-comma", "first_day_of_week": 1,
        "date_format": "dd.MM.yyyy", "hide_fraction": true,
    });
    assert_eq!(own, expected);
    assert_eq!(found(&app, &token, "12,50").await, 1);
    assert_eq!(found(&app, &token, "12.50").await, 0);
}
