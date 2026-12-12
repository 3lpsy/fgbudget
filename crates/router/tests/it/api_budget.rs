//! The budget side of fgbudget's own API through the real router: categories, a month and
//! what moves within it, the savings goal and the spending report.

use crate::support::TestApp;
use crate::support::api::{find, household, keys};
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Months, NaiveDate, Utc};
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const MISSING: StatusCode = StatusCode::NOT_FOUND;
const CONFLICT: StatusCode = StatusCode::CONFLICT;

fn first_of_month() -> NaiveDate {
    Utc::now().date_naive().with_day(1).unwrap()
}

fn month_text(date: NaiveDate) -> String {
    date.format("%Y-%m").to_string()
}

/// A group with one category in it: their ids.
async fn group_with_category(
    app: &TestApp,
    token: &str,
    group: &str,
    name: &str,
) -> (String, String) {
    let made = app.api_made("/category-groups", token, json!({"name": group}));
    let group_id = made.await["id"].as_str().unwrap().to_owned();
    let data = json!({"group_id": group_id, "name": name});
    let category = app.api_made("/categories", token, data).await;
    (group_id, category["id"].as_str().unwrap().to_owned())
}

async fn category_in(app: &TestApp, token: &str, group_id: &str, name: &str) -> String {
    let data = json!({"group_id": group_id, "name": name});
    let made = app.api_made("/categories", token, data).await;
    made["id"].as_str().unwrap().to_owned()
}

/// The row of a category in a month's view.
async fn month_category(app: &TestApp, token: &str, month: &str, group: &str, id: &str) -> Value {
    let view = app.api_get(&format!("/months/{month}"), token).await;
    let group = find(&view["groups"], "id", group);
    find(&group["categories"], "id", id).clone()
}

#[tokio::test]
async fn category_groups_and_categories_are_made_listed_and_edited() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let group = app
        .api_made("/category-groups", &token, json!({"name": "  Travel "}))
        .await;
    assert_eq!(
        keys(&group),
        ["categories", "hidden", "id", "is_income", "name"]
    );
    assert_eq!(group["name"], "Travel");
    assert_eq!(group["is_income"], false);
    let group_id = group["id"].as_str().unwrap();
    let data = json!({"group_id": group_id, "name": "Flights"});
    let category = app.api_made("/categories", &token, data.clone()).await;
    assert_eq!(keys(&category), ["group_id", "hidden", "id", "name"]);
    assert_eq!(category["group_id"], group_id);
    let category_id = category["id"].as_str().unwrap();

    let post = Method::POST;
    let patch = Method::PATCH;
    let again = Some(json!({"name": "travel"}));
    let clash = app.api_refused(post.clone(), "/category-groups", &token, again, CONFLICT);
    assert_eq!(clash.await, "conflict");
    let clash = app.api_refused(post.clone(), "/categories", &token, Some(data), CONFLICT);
    assert_eq!(clash.await, "conflict");
    let orphan = Some(json!({"group_id": "no-such-group", "name": "Trains"}));
    app.api_refused(post.clone(), "/categories", &token, orphan, MISSING)
        .await;
    let blank = Some(json!({"name": "   "}));
    app.api_refused(post, "/category-groups", &token, blank, BAD)
        .await;

    let category_path = format!("/categories/{category_id}");
    let edit = Some(json!({"name": "Air", "hidden": true}));
    let done = app
        .api_ok(patch.clone(), &category_path, &token, edit)
        .await;
    assert!(done.is_null());
    let group_path = format!("/category-groups/{group_id}");
    let edit = Some(json!({"name": "Trips"}));
    app.api_ok(patch.clone(), &group_path, &token, edit).await;
    let nowhere = Some(json!({"hidden": true}));
    app.api_refused(
        patch.clone(),
        "/categories/no-such",
        &token,
        nowhere.clone(),
        MISSING,
    )
    .await;
    app.api_refused(patch, "/category-groups/no-such", &token, nowhere, MISSING)
        .await;

    let groups = app.api_get("/category-groups", &token).await;
    let listed = find(&groups, "id", group_id);
    assert_eq!(listed["name"], "Trips");
    assert_eq!(listed["hidden"], false);
    let expected =
        json!([{"id": category_id, "group_id": group_id, "name": "Air", "hidden": true}]);
    assert_eq!(listed["categories"], expected);
}

#[tokio::test]
async fn a_month_shows_what_was_budgeted_and_the_savings_goal() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let (group, category) = group_with_category(&app, &token, "Savings Pots", "Rainy Day").await;
    let month = month_text(first_of_month());
    let cell = format!("/months/{month}/categories/{category}");
    let patch = Method::PATCH;
    let set = Some(json!({"budgeted": 95000, "carryover": true}));
    assert!(
        app.api_ok(patch.clone(), &cell, &token, set)
            .await
            .is_null()
    );

    let view = app.api_get(&format!("/months/{month}"), &token).await;
    assert_eq!(
        keys(&view),
        [
            "goal",
            "groups",
            "income",
            "month",
            "summary",
            "uncategorized"
        ]
    );
    assert_eq!(view["month"], month.as_str());
    let summary = [
        "for_next_month",
        "from_last_month",
        "held",
        "income_available",
        "last_month_overspent",
        "to_budget",
        "total_balance",
        "total_budgeted",
        "total_income",
        "total_spent",
    ];
    assert_eq!(keys(&view["summary"]), summary);
    assert_eq!(view["summary"]["total_budgeted"], -95000);
    assert_eq!(view["summary"]["to_budget"], -95000);
    assert_eq!(
        keys(&view["income"]),
        ["categories", "id", "name", "received"]
    );
    assert!(view["goal"].is_null());
    let shown = find(&view["groups"], "id", &group);
    let group_keys = [
        "average_spent",
        "balance",
        "budgeted",
        "categories",
        "hidden",
        "id",
        "name",
        "previous_spent",
        "spent",
    ];
    assert_eq!(keys(shown), group_keys);
    assert_eq!(shown["name"], "Savings Pots");
    assert_eq!(shown["budgeted"], 95000);
    let expected = json!({
        "id": category, "name": "Rainy Day", "hidden": false, "budgeted": 95000, "spent": 0,
        "balance": 95000, "carryover": true, "previous_spent": 0, "average_spent": 0,
    });
    assert_eq!(shown["categories"], json!([expected]));

    // The goal is the group's budgeted money against a target, and can be taken away.
    let put = Method::PUT;
    let goal = Some(json!({"group_id": group, "target": 100_000}));
    app.api_ok(put.clone(), "/savings-goal", &token, goal).await;
    let view = app.api_get(&format!("/months/{month}"), &token).await;
    let expected = json!({"group_id": group, "target": 100_000, "saved": 95000});
    assert_eq!(view["goal"], expected);
    let unknown = Some(json!({"group_id": "no-such-group", "target": 5}));
    app.api_refused(put.clone(), "/savings-goal", &token, unknown, MISSING)
        .await;
    let nothing = Some(json!({"group_id": group, "target": 0}));
    app.api_refused(put.clone(), "/savings-goal", &token, nothing, BAD)
        .await;
    app.api_ok(put, "/savings-goal", &token, Some(Value::Null))
        .await;
    let view = app.api_get(&format!("/months/{month}"), &token).await;
    assert!(view["goal"].is_null());

    // What a month and a budgeted amount may be.
    let negative = Some(json!({"budgeted": -1}));
    app.api_refused(patch.clone(), &cell, &token, negative, BAD)
        .await;
    let nowhere = format!("/months/{month}/categories/no-such");
    let set = Some(json!({"budgeted": 5}));
    app.api_refused(patch, &nowhere, &token, set, MISSING).await;
    let get = Method::GET;
    for bad in ["2026-13", "202611", "november"] {
        let path = format!("/months/{bad}");
        app.api_refused(get.clone(), &path, &token, None, BAD).await;
    }
    let far = first_of_month() + Months::new(25);
    let path = format!("/months/{}", month_text(far));
    app.api_refused(get, &path, &token, None, BAD).await;
}

#[tokio::test]
async fn money_moves_between_categories_and_the_month_to_budget() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let (group, from) = group_with_category(&app, &token, "Fun", "Concerts").await;
    let to = category_in(&app, &token, &group, "Games").await;
    let month = month_text(first_of_month());
    let cell = format!("/months/{month}/categories/{from}");
    let set = Some(json!({"budgeted": 5000}));
    app.api_ok(Method::PATCH, &cell, &token, set).await;

    let moves = format!("/months/{month}/moves");
    let post = Method::POST;
    let between = json!({"from_category_id": from, "to_category_id": to, "amount": 2000});
    let done = app
        .api_ok(post.clone(), &moves, &token, Some(between))
        .await;
    assert!(done.is_null());
    let filled = json!({"from_category_id": null, "to_category_id": to, "amount": 1000});
    app.api_ok(post.clone(), &moves, &token, Some(filled)).await;
    let back = json!({"from_category_id": from, "to_category_id": null, "amount": 500});
    app.api_ok(post.clone(), &moves, &token, Some(back)).await;
    let budgeted = |row: Value| row["budgeted"].as_i64().unwrap();
    let left = month_category(&app, &token, &month, &group, &from).await;
    let gained = month_category(&app, &token, &month, &group, &to).await;
    assert_eq!((budgeted(left), budgeted(gained)), (2500, 3000));

    for (from_id, to_id, amount) in [
        (json!(null), json!(null), 100),
        (json!(from), json!(from), 100),
        (json!(from), json!(to), 0),
        (json!(from), json!(to), -5),
    ] {
        let data = json!({"from_category_id": from_id, "to_category_id": to_id, "amount": amount});
        app.api_refused(post.clone(), &moves, &token, Some(data), BAD)
            .await;
    }
    let nowhere = json!({"from_category_id": from, "to_category_id": "no-such", "amount": 1});
    app.api_refused(post, &moves, &token, Some(nowhere), MISSING)
        .await;
}

#[tokio::test]
async fn last_month_and_the_average_come_from_the_months_before_and_the_report_agrees() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let (group, category) = group_with_category(&app, &token, "Food", "Groceries").await;
    let account =
        json!({"name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0});
    let account = app.api_made("/accounts", &token, account).await;
    let this_month = first_of_month();
    let last_month = this_month - Months::new(1);
    let spent = json!({
        "date": last_month.format("%Y-%m-%d").to_string(), "account_id": account["id"],
        "payee_name": "Fernhill Market", "category_id": category, "amount": -1200, "notes": "",
        "cleared": true, "transfer_account_id": null, "splits": [],
    });
    app.api_made("/transactions", &token, spent).await;

    let month = month_text(this_month);
    let row = month_category(&app, &token, &month, &group, &category).await;
    assert_eq!(row["spent"], 0);
    assert_eq!(row["previous_spent"], -1200);
    // The budget begins three months before its first transaction: four months to average.
    assert_eq!(row["average_spent"], -300);
    let before = month_category(&app, &token, &month_text(last_month), &group, &category).await;
    assert_eq!(before["spent"], -1200);
    assert_eq!(before["balance"], -1200);

    let from = month_text(last_month);
    let report = app
        .api_get(&format!("/reports/spending?from={from}&to={month}"), &token)
        .await;
    assert_eq!(keys(&report), ["categories", "months", "plan"]);
    assert_eq!(report["months"], json!([from, month]));
    let expected = json!([{
        "category_id": category, "category_name": "Groceries", "group_name": "Food",
        "spent": [1200, 0],
    }]);
    assert_eq!(report["categories"], expected);
    let expected = json!([
        {"month": from, "budgeted": 0, "spent": 1200},
        {"month": month, "budgeted": 0, "spent": 0},
    ]);
    assert_eq!(report["plan"], expected);

    // Months before the budget began are left out; a report is 1 to 24 months, in order.
    let long_ago = month_text(this_month - Months::new(20));
    let report = app
        .api_get(
            &format!("/reports/spending?from={long_ago}&to={month}"),
            &token,
        )
        .await;
    assert_eq!(report["months"].as_array().unwrap().len(), 5);
    let get = Method::GET;
    let too_long = month_text(this_month - Months::new(24));
    for query in [
        format!("from={month}&to={from}"),
        format!("from={too_long}&to={month}"),
        format!("from={month}"),
        format!("from={month}&to=soon"),
        format!("from={month}&to={month}&by=week"),
    ] {
        let path = format!("/reports/spending?{query}");
        app.api_refused(get.clone(), &path, &token, None, BAD).await;
    }
}
