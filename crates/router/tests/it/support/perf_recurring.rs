//! Recurring items over the five-year budget: ten invented monthly series added to its
//! history, a scan of all of it, every read, a decision of ten and its undo, and the edits.

use axum::http::Method;
use chrono::{Datelike, Utc};
use serde_json::json;

use super::TestApp;
use super::bridge::worker;
use super::measure::Report;
use super::recurring::{DECIDE, ITEMS, SCAN, UNDO, charge, charges, decide, item, monthly_day};

const SERIES: usize = 10;

/// Ten payees charged the same each month for four months, on an on-budget account.
async fn add_series(app: &TestApp, token: &str) {
    for index in 0..SERIES {
        let payee = format!("Invented subscription {index:02}");
        let amount = -(1_000 + index as i64 * 100);
        for back in 0..4 {
            let data = charge("acct-1", &payee, amount, monthly_day(back));
            app.api_made("/transactions", token, data).await;
        }
    }
}

async fn get(app: &TestApp, report: &mut Report, name: &str, path: &str, token: &str) {
    report.time(name, None, app.api_get(path, token)).await;
}

pub async fn recurring(app: &TestApp, report: &mut Report, token: &str) {
    add_series(app, token).await;
    let pass = app.api_ok(Method::POST, SCAN, token, None);
    let found = report
        .time("POST /recurring/scan, five years", None, pass)
        .await;
    assert!(
        found["new"]
            .as_u64()
            .is_some_and(|new| new >= SERIES as u64),
        "{found}"
    );

    let page = app.api_get("/recurring/suggestions/page?size=500", token);
    let page = report
        .time("GET /recurring/suggestions/page, populated", None, page)
        .await;
    let waiting = page["items"].as_array().unwrap();
    let ten: Vec<&str> = waiting
        .iter()
        .take(SERIES)
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    let confirm = app.api_ok(Method::POST, DECIDE, token, Some(decide(&ten, "confirm")));
    let name = "POST /recurring/suggestions/decide, 10 suggestions";
    let done = report.time(name, None, confirm).await;
    assert_eq!(done["done"], SERIES, "{done}");
    let made = done["undo"]["item_ids"][0].as_str().unwrap().to_owned();

    let month = Utc::now().date_naive();
    let month = format!("{}-{:02}", month.year(), month.month());
    for (name, path) in [
        (
            "GET /recurring/breakdown",
            "/recurring/breakdown".to_owned(),
        ),
        ("GET /recurring/summary", "/recurring/summary".to_owned()),
        (
            "GET /recurring/items/page",
            "/recurring/items/page".to_owned(),
        ),
        (
            "GET /recurring/suggestions/page",
            "/recurring/suggestions/page".to_owned(),
        ),
        (
            "GET /recurring/upcoming",
            "/recurring/upcoming?days=90".to_owned(),
        ),
        (
            "GET /recurring/commitments/{month}",
            format!("/recurring/commitments/{month}"),
        ),
        ("GET /recurring/items/{id}", item(&made)),
        ("GET /recurring/items/{id}/charges/page", charges(&made)),
    ] {
        get(app, report, name, &path, token).await;
    }
    let range = json!({"amount_low": -900, "amount_high": -1_200, "status": "paused"});
    let path = item(&made);
    let edit = app.api_ok(Method::PATCH, &path, token, Some(range));
    report.time("PATCH /recurring/items/{id}", None, edit).await;

    let undo = app.api_ok(Method::POST, UNDO, token, Some(done["undo"].clone()));
    let name = "POST /recurring/suggestions/undo, 10 items";
    let back = report.time(name, None, undo).await;
    assert_eq!(back["done"], SERIES, "{back}");

    let gym = charge("acct-1", "Invented gym", -3_900, monthly_day(0));
    let paid = app.api_made("/transactions", token, gym);
    let paid = paid.await["id"].as_str().unwrap().to_owned();
    let new = json!({"transaction_id": paid, "cadence": "monthly"});
    let post = app.api_ok(Method::POST, ITEMS, token, Some(new));
    let made = report
        .time("POST /recurring/items, from a transaction", None, post)
        .await;
    let id = made["item"]["id"].as_str().unwrap().to_owned();
    let path = item(&id);
    let delete = app.api_ok(Method::DELETE, &path, token, None);
    report
        .time("DELETE /recurring/items/{id}", None, delete)
        .await;

    // The worker's own pass after the router's: a scan that finds what it already knows.
    let bridge = worker(app, false, None);
    let run = bridge.run_file(super::api::HOME, true, Utc::now());
    let name = "worker run: inbox and recurring upkeep, asked";
    let summary = report.time(name, None, run).await.unwrap();
    assert_eq!(summary.failed_steps, 0);
    assert!(summary.recurring.is_some(), "the recurring step ran");
}
