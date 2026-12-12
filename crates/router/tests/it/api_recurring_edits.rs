//! What recurring edits and scans keep, against the real router with invented charges: the
//! other subscription at a payee, a free suggestion slot, a cleared category, a client's
//! weekend rule and a month-end day.

use crate::support;
use crate::support::TestApp;
use crate::support::api::HOME;
use crate::support::proposals::{group, id};
use crate::support::recurring::{
    DECIDE, ITEMS, charge, decide, item, monthly_day, on, scan, series, started, suggestions,
};
use axum::http::Method;
use chrono::{NaiveDate, Utc};
use fgbudget_actual_queries::stored_schedule;
use fgbudget_actual_schedules::{Terms, When, next_date};
use fgbudget_changes::{new_id, set_schedule_conditions};
use fgbudget_file_store::FileId;
use fgbudget_queries::{FoundSeries, find_file, keep_recurring_suggestions};
use serde_json::{Value, json};

/// Rewrites a schedule's recurrence as an Actual client would, through the budget's own lease.
async fn edit_recurrence(app: &TestApp, schedule_id: &str, edit: impl FnOnce(&mut Value)) {
    let file = find_file(&app.db, HOME).await.unwrap().unwrap();
    let file_id = FileId::parse(HOME).unwrap();
    let now = Utc::now().timestamp_millis() as u64;
    let mut lease = app.state.budgets.lock(&file_id).await;
    let live = lease.budget(&file, now).await.unwrap().db();
    let stored = stored_schedule(live, schedule_id).await.unwrap().unwrap();
    let mut terms = Terms::read(&stored.conditions).unwrap();
    let Some(When::Recurs(config)) = &mut terms.when else {
        panic!("{schedule_id} has no recurrence")
    };
    edit(config);
    let changes = set_schedule_conditions(live, schedule_id, &terms.write())
        .await
        .unwrap();
    lease.emit(&file, &changes, now).await.unwrap();
}

/// The recurrence a schedule's rule holds now.
async fn recurrence(app: &TestApp, schedule_id: &str) -> Value {
    let file = find_file(&app.db, HOME).await.unwrap().unwrap();
    let file_id = FileId::parse(HOME).unwrap();
    let now = Utc::now().timestamp_millis() as u64;
    let mut lease = app.state.budgets.lock(&file_id).await;
    let live = lease.budget(&file, now).await.unwrap().db();
    let stored = stored_schedule(live, schedule_id).await.unwrap().unwrap();
    match Terms::read(&stored.conditions).unwrap().when {
        Some(When::Recurs(config)) => config,
        _ => panic!("{schedule_id} has no recurrence"),
    }
}

#[tokio::test]
async fn confirming_one_amount_keeps_the_other_subscription_at_the_payee() {
    let (app, token, account) = started().await;
    for amount in [-1200, -4500] {
        series(&app, &token, (&account, "Invented Streaming"), amount, 4).await;
    }
    scan(&app, &token).await;
    let found = suggestions(&app, &token).await;
    assert_eq!(found.len(), 2);
    let chosen = found[0]["id"].as_str().unwrap();
    app.api_ok(
        Method::POST,
        DECIDE,
        &token,
        Some(decide(&[chosen], "confirm")),
    )
    .await;
    scan(&app, &token).await;
    let remaining = suggestions(&app, &token).await;
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0]["id"], found[1]["id"]);
}

#[tokio::test]
async fn dismissing_the_top_series_frees_the_only_suggestion_slot() {
    let (mut app, token, account) = started().await;
    app.set_recurring(fgbudget_handlers::RecurringSettings {
        max_suggestions: 1,
        ..on()
    });
    for payee in ["Invented Alpha", "Invented Beta"] {
        series(&app, &token, (&account, payee), -1200, 4).await;
    }
    scan(&app, &token).await;
    let first = suggestions(&app, &token).await;
    assert_eq!(first.len(), 1);
    let chosen = first[0]["id"].as_str().unwrap();
    let dismissed = app
        .api_ok(
            Method::POST,
            DECIDE,
            &token,
            Some(decide(&[chosen], "dismiss")),
        )
        .await;
    assert_eq!(scan(&app, &token).await["new"], 1);
    let second = suggestions(&app, &token).await;
    assert_eq!(second.len(), 1);
    assert_ne!(second[0]["payee_id"], first[0]["payee_id"]);
    // Undo makes the original fingerprint eligible again.
    app.api_ok(
        Method::POST,
        support::recurring::UNDO,
        &token,
        Some(dismissed["undo"].clone()),
    )
    .await;
    scan(&app, &token).await;
    let restored = suggestions(&app, &token).await;
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0]["id"], first[0]["id"]);
}

#[tokio::test]
async fn clearing_a_category_survives_reload_and_removes_its_commitment() {
    let (app, token, account) = started().await;
    let group_id = group(&app, &token, "Invented group").await;
    let category = id(&app
        .api_made(
            "/categories",
            &token,
            json!({"group_id": group_id, "name": "Invented bills"}),
        )
        .await);
    let mut data = charge(&account, "Invented Gym", -3900, monthly_day(0));
    data["category_id"] = json!(category);
    let transaction = id(&app.api_made("/transactions", &token, data).await);
    let made = app
        .api_made(
            ITEMS,
            &token,
            json!({"transaction_id": transaction, "cadence": "monthly"}),
        )
        .await;
    let path = item(made["item"]["id"].as_str().unwrap());
    assert_eq!(made["item"]["category_id"], category);
    let cleared = app
        .api_ok(
            Method::PATCH,
            &path,
            &token,
            Some(json!({"category_id": ""})),
        )
        .await;
    assert!(cleared["item"]["category_id"].is_null(), "{cleared}");
    assert!(app.api_get(&path, &token).await["item"]["category_id"].is_null());
    let month = monthly_day(0).format("%Y-%m");
    let commitments = app
        .api_get(&format!("/recurring/commitments/{month}"), &token)
        .await;
    assert_eq!(commitments["categories"], json!([]));
}

#[tokio::test]
async fn editing_dates_keeps_the_client_weekend_rule_and_the_day_it_moved_from() {
    let (app, token, account) = started().await;
    let transaction = id(&app
        .api_made(
            "/transactions",
            &token,
            charge(&account, "Invented Gym", -3900, monthly_day(0)),
        )
        .await);
    let made = app
        .api_made(
            ITEMS,
            &token,
            json!({"transaction_id": transaction, "cadence": "monthly"}),
        )
        .await;
    let schedule_id = made["item"]["id"].as_str().unwrap();
    edit_recurrence(&app, schedule_id, |config| {
        config["skipWeekend"] = json!(true);
        config["weekendSolveMode"] = json!("before");
        config["fromNewerClient"] = json!("kept");
    })
    .await;
    // 15 December 2030 is a Sunday, so the client rule shows the Friday before it.
    let path = item(schedule_id);
    let edit = Some(json!({"next_due": "2030-12-15"}));
    let edited = app.api_ok(Method::PATCH, &path, &token, edit).await;
    assert_eq!(edited["item"]["next_due"], "2030-12-13");
    let config = recurrence(&app, schedule_id).await;
    assert_eq!(config["skipWeekend"], true);
    assert_eq!(config["weekendSolveMode"], "before");
    assert_eq!(config["fromNewerClient"], "kept");
    // A new cadence starts from the Sunday the shown Friday stands for, not from the Friday.
    let edit = Some(json!({"cadence": "quarterly"}));
    let quarterly = app.api_ok(Method::PATCH, &path, &token, edit).await;
    assert_eq!(quarterly["item"]["cadence"], "quarterly");
    assert_eq!(quarterly["item"]["next_due"], "2030-12-13");
    let config = recurrence(&app, schedule_id).await;
    assert_eq!(
        (&config["start"], &config["interval"]),
        (&json!("2030-12-15"), &json!(3))
    );
    assert_eq!(config["patterns"], json!([]));
}

#[tokio::test]
async fn an_item_from_a_month_end_suggestion_stays_on_the_last_day() {
    let (app, token, account) = started().await;
    let mut charges = Vec::new();
    for day in ["2025-11-30", "2025-12-31", "2026-01-31"] {
        let day = NaiveDate::parse_from_str(day, "%Y-%m-%d").unwrap();
        let data = charge(&account, "Invented Rent", -90_000, day);
        charges.push(app.api_made("/transactions", &token, data).await);
    }
    // Kept as a scan keeps one: February cut its next date below the series' day.
    let series = json!({
        "payee": charges[0]["payee_id"], "account": account, "cadence": "monthly",
        "typical": -90_000, "lowest": -90_000, "highest": -90_000,
        "first": "2025-11-30", "last": "2026-01-31", "next_due": "2026-02-28",
        "confidence": 80, "missed_cycles": 0, "price_steps": 0, "variable": false,
        "charges": charges.iter().map(id).collect::<Vec<_>>(),
    });
    let found = FoundSeries {
        id: new_id(),
        fingerprint: "invented-rent-month-end".to_owned(),
        confidence: 80,
        payload: series.to_string(),
    };
    let kept = [found.clone()];
    let stored = keep_recurring_suggestions(&app.db, HOME, &kept, Utc::now());
    assert_eq!(stored.await.unwrap(), 1);
    let new = json!({"suggestion_id": found.id, "cadence": "monthly"});
    let made = app.api_made(ITEMS, &token, new).await;
    assert_eq!(made["item"]["next_due"], "2026-02-28");
    let config = recurrence(&app, made["item"]["id"].as_str().unwrap()).await;
    assert_eq!(config["patterns"], json!([{"type": "day", "value": -1}]));
    assert_eq!(
        next_date(
            &When::Recurs(config),
            NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
        ),
        NaiveDate::from_ymd_opt(2026, 3, 31)
    );
}
