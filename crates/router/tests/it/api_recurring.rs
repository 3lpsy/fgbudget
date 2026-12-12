//! Recurring items through the real router: the switched-off answers, who may write, and a
//! series found, confirmed, taken back and dismissed. Every payee and amount is invented.

use crate::support::TestApp;
use crate::support::api::{household, keys};
use crate::support::recurring::{
    DECIDE, ITEMS, ITEMS_PAGE, NO_ITEM, SCAN, SUGGESTIONS_PAGE, SUMMARY, UNDO, UPCOMING, charges,
    decide, item, items, linked, scan, series, started, suggestions,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

const OFF: StatusCode = StatusCode::CONFLICT;
const DENIED: StatusCode = StatusCode::FORBIDDEN;
const NO_SUGGESTION: &str = "6c3f9d2e-4a5b-4c7d-8e9f-2b3c4d5e6f70";
const NO_THIRD: &str = "7d4a0e3f-5b6c-4d8e-9fa0-3c4d5e6f7081";

/// Every write of the feature, with a body where one is read.
fn writes() -> Vec<(Method, String, Option<Value>)> {
    let new = json!({"payee_id": NO_ITEM, "cadence": "monthly", "amount": -1299});
    let undo = json!({"suggestion_ids": [NO_ITEM], "item_ids": [], "action": "confirm"});
    vec![
        (Method::POST, ITEMS.to_owned(), Some(new)),
        (Method::PATCH, item(NO_ITEM), Some(json!({"name": "x"}))),
        (Method::DELETE, item(NO_ITEM), None),
        (
            Method::POST,
            DECIDE.to_owned(),
            Some(decide(&[NO_ITEM], "dismiss")),
        ),
        (Method::POST, UNDO.to_owned(), Some(undo)),
        (Method::POST, SCAN.to_owned(), None),
    ]
}

#[tokio::test]
async fn recurring_off_reads_answer_empty_and_everything_else_is_feature_disabled() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let empty = json!({"items": [], "next": null});

    let summary = app.api_get(SUMMARY, &token).await;
    assert_eq!(summary["enabled"], false, "{summary}");
    assert_eq!(
        (summary["active"].clone(), summary["monthly"].clone()),
        (json!(0), json!(0))
    );
    for path in [
        ITEMS_PAGE.to_owned(),
        SUGGESTIONS_PAGE.to_owned(),
        charges(NO_ITEM),
    ] {
        assert_eq!(app.api_get(&path, &token).await, empty, "{path}");
    }
    let upcoming = app.api_get(UPCOMING, &token).await;
    assert_eq!(upcoming, json!({"enabled": false, "days": 30, "due": []}));
    let month = app.api_get("/recurring/commitments/2026-11", &token).await;
    let none = json!({"enabled": false, "month": "2026-11", "categories": []});
    assert_eq!(month, none);

    // One item's read has no empty answer: it is refused as the writes are.
    let code = app
        .api_refused(Method::GET, &item(NO_ITEM), &token, None, OFF)
        .await;
    assert_eq!(code, "feature-disabled");
    for (method, path, data) in writes() {
        let label = format!("{method} {path}");
        let code = app.api_refused(method, &path, &token, data, OFF).await;
        assert_eq!(code, "feature-disabled", "{label}");
    }
}

#[tokio::test]
async fn recurring_a_read_only_key_reads_and_writes_nothing() {
    let (app, token, checking) = started().await;
    series(&app, &token, (&checking, "Invented Streaming"), -1299, 4).await;
    scan(&app, &token).await;
    let waiting = suggestions(&app, &token).await;
    let reader = app.key(&token, true).await;

    let seen = app.api_get(SUGGESTIONS_PAGE, &reader).await;
    assert_eq!(seen["items"].as_array().unwrap().len(), waiting.len());
    assert_eq!(app.api_get(SUMMARY, &reader).await["enabled"], true);
    for (method, path, data) in writes() {
        let label = format!("{method} {path}");
        let reply = app.api(method, &path, Some(&reader), data).await;
        assert_eq!(reply.status, DENIED, "{label}: {}", reply.body);
    }
    assert_eq!(suggestions(&app, &token).await, waiting, "a refusal wrote");
    assert!(items(&app, &token).await.is_empty(), "a refusal wrote");
}

#[tokio::test]
async fn recurring_a_series_is_suggested_confirmed_taken_back_and_dismissed() {
    let (app, token, checking) = started().await;
    let rows = series(&app, &token, (&checking, "Invented Streaming"), -1299, 4).await;
    let once = series(&app, &token, (&checking, "Invented Hardware"), -4550, 1).await;

    let found = scan(&app, &token).await;
    assert_eq!(
        found,
        json!({"found": 1, "new": 1, "suggestions": 1}),
        "the one series"
    );
    let waiting = suggestions(&app, &token).await;
    let suggestion = &waiting[0];
    let expected = [
        "account",
        "account_id",
        "amount",
        "amount_high",
        "amount_low",
        "annual",
        "cadence",
        "confidence",
        "first",
        "id",
        "last",
        "missed_cycles",
        "monthly",
        "next_due",
        "payee",
        "payee_id",
        "price_steps",
        "transaction_ids",
    ];
    assert_eq!(keys(suggestion), expected);
    assert_eq!(suggestion["cadence"], "monthly");
    assert_eq!(suggestion["amount"], -1299);
    assert_eq!(suggestion["payee"], "Invented Streaming");
    assert_eq!(suggestion["transaction_ids"], json!(rows));
    let id = suggestion["id"].as_str().unwrap();
    assert_eq!(
        scan(&app, &token).await["new"],
        0,
        "a second pass suggests it once"
    );

    let done = app.api_ok(
        Method::POST,
        DECIDE,
        &token,
        Some(decide(&[id, id, NO_ITEM, NO_ITEM], "confirm")),
    );
    let done = done.await;
    // Each id named twice counts once: one item made, one id skipped.
    assert_eq!(
        done["undo"]["item_ids"].as_array().map(Vec::len),
        Some(1),
        "{done}"
    );
    assert_eq!(
        (done["done"].clone(), done["suggestions"].clone()),
        (json!(1), json!(0))
    );
    assert_eq!(done["skipped"], json!([NO_ITEM]), "{done}");
    let made = done["undo"]["item_ids"][0].as_str().unwrap().to_owned();
    let listed = items(&app, &token).await;
    assert_eq!(listed.len(), 1, "{listed:?}");
    let shown = &listed[0];
    assert_eq!(
        (shown["id"].as_str(), shown["origin"].as_str()),
        (Some(made.as_str()), Some("detected"))
    );
    assert_eq!(
        (shown["charges"].clone(), shown["status"].clone()),
        (json!(4), json!("active"))
    );
    for row in &rows {
        assert_eq!(
            linked(&app, &token, row).await,
            json!(made),
            "{row} is linked"
        );
    }
    assert_eq!(linked(&app, &token, &once[0]).await, Value::Null);
    let page = app
        .api_get(&format!("{}?size=3", charges(&made)), &token)
        .await;
    let newest: Vec<&Value> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["id"])
        .collect();
    assert_eq!(newest, [&json!(rows[3]), &json!(rows[2]), &json!(rows[1])]);
    assert!(page["next"].is_string(), "a fourth charge waits: {page}");
    assert_eq!(app.api_get(SUMMARY, &token).await["active"], 1);

    let undo = done["undo"].clone();
    let back = app.api_ok(Method::POST, UNDO, &token, Some(undo)).await;
    assert_eq!(
        (back["done"].clone(), back["suggestions"].clone()),
        (json!(1), json!(1))
    );
    assert!(items(&app, &token).await.is_empty(), "the item is gone");
    let gone = app
        .api_refused(
            Method::GET,
            &item(&made),
            &token,
            None,
            StatusCode::NOT_FOUND,
        )
        .await;
    assert_eq!(gone, "exists");
    for row in &rows {
        assert_eq!(
            linked(&app, &token, row).await,
            Value::Null,
            "{row} is unlinked"
        );
    }

    let dismissed = app.api_ok(Method::POST, DECIDE, &token, Some(decide(&[id], "dismiss")));
    assert_eq!(dismissed.await["done"], 1);
    assert!(suggestions(&app, &token).await.is_empty());
    let again = scan(&app, &token).await;
    assert_eq!(
        again,
        json!({"found": 0, "new": 0, "suggestions": 0}),
        "dismissed for good"
    );
}

#[tokio::test]
async fn recurring_a_decision_names_at_most_the_bulk_limit() {
    let (mut app, token, _) = started().await;
    app.set_bulk_max_items(2);
    let three = [NO_ITEM, NO_SUGGESTION, NO_THIRD];
    let three_ids = decide(&three, "dismiss");
    let code = app.api_refused(
        Method::POST,
        DECIDE,
        &token,
        Some(three_ids),
        StatusCode::BAD_REQUEST,
    );
    assert_eq!(code.await, "invalid");
    let undo = json!({"suggestion_ids": three, "action": "dismiss"});
    let code = app.api_refused(
        Method::POST,
        UNDO,
        &token,
        Some(undo),
        StatusCode::BAD_REQUEST,
    );
    assert_eq!(code.await, "invalid");
}
