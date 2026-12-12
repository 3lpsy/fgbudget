//! Money figures through fgbudget's own API where the budget changes under them: a hold
//! over an automatic one, months outside the budget, far reports, and transfers that leave
//! the budget or stop leaving it.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, find, household};
use crate::support::budget::{Downloaded, NODE_A, envelope, sync_request};
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Months, NaiveDate, Utc};
use fgbudget_actual_orm::transaction;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;

fn first_of_month() -> NaiveDate {
    Utc::now().date_naive().with_day(1).unwrap()
}

fn month_text(date: NaiveDate) -> String {
    date.format("%Y-%m").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn account(app: &TestApp, token: &str, name: &str, on_budget: bool) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": on_budget, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

/// A transaction dated today as the UI enters one.
fn entry(account: &str, payee: &str, category: Option<&str>, amount: i64) -> Value {
    let today = Utc::now().date_naive().format("%Y-%m-%d").to_string();
    json!({
        "date": today, "account_id": account, "payee_name": payee, "category_id": category,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    })
}

/// The first expense group of this month and its first category: their ids.
async fn first_category(app: &TestApp, token: &str) -> (String, String) {
    let month = month_text(first_of_month());
    let view = app.api_get(&format!("/months/{month}"), token).await;
    let group = &view["groups"][0];
    (id(group), id(&group["categories"][0]))
}

/// What a category spent this month.
async fn spent(app: &TestApp, token: &str, group: &str, category: &str) -> i64 {
    let month = month_text(first_of_month());
    let view = app.api_get(&format!("/months/{month}"), token).await;
    let group = find(&view["groups"], "id", group);
    let row = find(&group["categories"], "id", category);
    row["spent"].as_i64().unwrap()
}

/// What this month holds and what it has left to budget.
async fn held_and_left(app: &TestApp, token: &str) -> (i64, i64) {
    let month = month_text(first_of_month());
    let view = app.api_get(&format!("/months/{month}"), token).await;
    let figure = |name: &str| view["summary"][name].as_i64().unwrap();
    (figure("held"), figure("to_budget"))
}

#[tokio::test]
async fn money_a_hold_by_hand_replaces_an_automatic_one_with_what_was_asked() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let month = month_text(first_of_month());
    let view = app.api_get(&format!("/months/{month}"), &token).await;
    let income = id(&view["income"]["categories"][0]);
    let pay = entry(&checking, "Brightwater Mill", Some(&income), 100_000);
    app.api_made("/transactions", &token, pay).await;
    // What an Actual client's auto hold on the income category leaves: all of it held.
    let cell = format!("/months/{month}/categories/{income}");
    let flag = Some(json!({"carryover": true}));
    app.api_ok(Method::PATCH, &cell, &token, flag).await;
    assert_eq!(held_and_left(&app, &token).await, (100_000, 0), "auto");

    let hold = format!("/months/{month}/hold");
    let less = Some(json!({"amount": 40_000}));
    app.api_ok(Method::PUT, &hold, &token, less).await;
    assert_eq!(held_and_left(&app, &token).await, (40_000, 60_000), "less");
    let all = Some(json!({"amount": 100_000}));
    app.api_ok(Method::PUT, &hold, &token, all).await;
    assert_eq!(held_and_left(&app, &token).await, (100_000, 0), "all");
    let over = Some(json!({"amount": 100_001}));
    app.api_refused(Method::PUT, &hold, &token, over, BAD).await;
    // Released, the automatic hold is back.
    let less = Some(json!({"amount": 25_000}));
    app.api_ok(Method::PUT, &hold, &token, less).await;
    app.api_ok(Method::DELETE, &hold, &token, None).await;
    assert_eq!(held_and_left(&app, &token).await, (100_000, 0), "released");
}

#[tokio::test]
async fn money_a_month_before_the_budget_began_takes_no_changes() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let (_, food) = first_category(&app, &token).await;
    // With no transaction the budget begins three months back.
    let begins = first_of_month() - Months::new(3);
    let cell = |month: NaiveDate| format!("/months/{}/categories/{food}", month_text(month));
    let set = Some(json!({"budgeted": 500, "carryover": true}));
    app.api_ok(Method::PATCH, &cell(begins), &token, set.clone())
        .await;

    let long_ago = NaiveDate::from_ymd_opt(1995, 6, 1).unwrap();
    for early in [begins - Months::new(1), long_ago] {
        let month = month_text(early);
        app.api_refused(Method::PATCH, &cell(early), &token, set.clone(), BAD)
            .await;
        let moves = format!("/months/{month}/moves");
        let fill = json!({"from_category_id": null, "to_category_id": food, "amount": 1});
        app.api_refused(Method::POST, &moves, &token, Some(fill), BAD)
            .await;
        let hold = format!("/months/{month}/hold");
        let one = Some(json!({"amount": 1}));
        app.api_refused(Method::PUT, &hold, &token, one, BAD).await;
        // It is still read: a month with nothing in it.
        let view = app.api_get(&format!("/months/{month}"), &token).await;
        assert_eq!(view["summary"]["total_budgeted"], 0, "{month}");
    }
}

#[tokio::test]
async fn money_a_report_cannot_reach_past_the_months_the_view_shows() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let edge = month_text(first_of_month() + Months::new(24));
    let path = format!("/reports/spending?from={edge}&to={edge}");
    let report = app.api_get(&path, &token).await;
    assert_eq!(report["months"], json!([edge.as_str()]));

    let past = month_text(first_of_month() + Months::new(25));
    for query in [
        format!("from={past}&to={past}"),
        "from=9998-01&to=9999-12".to_owned(),
    ] {
        let path = format!("/reports/spending?{query}");
        app.api_refused(Method::GET, &path, &token, None, BAD).await;
    }
}

#[tokio::test]
async fn money_a_transfer_that_leaves_the_budget_keeps_its_category_through_an_edit() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let savings = account(&app, &token, "Savings", true).await;
    let mortgage = account(&app, &token, "Mortgage", false).await;
    let (group, housing) = first_category(&app, &token).await;

    let mut payment = entry(&checking, "", Some(&housing), -2500);
    payment["transfer_account_id"] = json!(mortgage);
    let sent = app.api_made("/transactions", &token, payment.clone()).await;
    assert_eq!(sent["category_id"], housing.as_str(), "entered");
    assert_eq!(sent["needs_category"], false);
    assert_eq!(
        spent(&app, &token, &group, &housing).await,
        -2500,
        "entered"
    );

    // Edited as the form sends it back: the category it has stays.
    let path = format!("/transactions/{}", id(&sent));
    payment["notes"] = json!("November");
    let edited = app.api_ok(Method::PUT, &path, &token, Some(payment.clone()));
    assert_eq!(edited.await["category_id"], housing.as_str(), "edited");
    assert_eq!(spent(&app, &token, &group, &housing).await, -2500, "edited");

    // Pointed at an on-budget account it is a move within the budget: no category, no spending.
    payment["transfer_account_id"] = json!(savings);
    let moved = app.api_ok(Method::PUT, &path, &token, Some(payment)).await;
    assert_eq!(moved["category_id"], Value::Null, "moved");
    assert_eq!(moved["needs_category"], false);
    assert_eq!(spent(&app, &token, &group, &housing).await, 0, "moved");
}

#[tokio::test]
async fn money_an_account_coming_on_budget_stops_counting_its_transfers_as_spending() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let mortgage = account(&app, &token, "Mortgage", false).await;
    let (group, housing) = first_category(&app, &token).await;
    let mut payment = entry(&checking, "", Some(&housing), -2500);
    payment["transfer_account_id"] = json!(mortgage);
    let sent = app.api_made("/transactions", &token, payment).await;
    assert_eq!(
        spent(&app, &token, &group, &housing).await,
        -2500,
        "off budget"
    );

    let path = format!("/accounts/{mortgage}");
    let on = Some(json!({"on_budget": true}));
    app.api_ok(Method::PATCH, &path, &token, on).await;
    assert_eq!(spent(&app, &token, &group, &housing).await, 0, "on budget");
    let query = format!("/transactions?account_id={checking}");
    let page = app.api_get(&query, &token).await;
    let row = find(&page["items"], "id", &id(&sent));
    assert_eq!(row["category_id"], Value::Null);
    assert_eq!(row["needs_category"], false);
}

/// The stored rows of a split's parts, as the next download holds them.
async fn stored_parts(app: &TestApp, token: &str, split: &str) -> Vec<transaction::Model> {
    let file = Downloaded::open(&app.download(token, HOME).await.body).await;
    let parts = transaction::Entity::find()
        .filter(transaction::Column::ParentId.eq(split))
        .filter(transaction::Column::Tombstone.eq(0));
    parts.all(&file.db).await.unwrap()
}

#[tokio::test]
async fn money_an_edited_split_keeps_the_payee_a_part_has_of_its_own() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let checking = account(&app, &token, "Checking", true).await;
    let (_, food) = first_category(&app, &token).await;
    let mut split = entry(&checking, "Fernhill Market", None, -9000);
    split["splits"] = json!([
        {"category_id": food, "amount": -6000, "notes": ""},
        {"category_id": null, "amount": -3000, "notes": ""},
    ]);
    let made = app.api_made("/transactions", &token, split.clone()).await;
    let other = app.api_made("/payees", &token, json!({"name": "Harbor Books"}));
    let other = id(&other.await);

    // An Actual client gives one part a payee of its own, as its split editor can.
    let part = stored_parts(&app, &token, &id(&made)).await.remove(0);
    let at = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let at = format!("{at}-0000-{NODE_A}");
    let own = envelope(
        &at,
        "transactions",
        &part.id,
        "description",
        &format!("S:{other}"),
    );
    app.synced(&token, &sync_request(HOME, &group, vec![own]))
        .await;

    // The form knows no part payees: an edit of the notes must not hand them the split's.
    split["notes"] = json!("two shops");
    let path = format!("/transactions/{}", id(&made));
    app.api_ok(Method::PUT, &path, &token, Some(split)).await;
    let after = stored_parts(&app, &token, &id(&made)).await;
    let kept = after.iter().find(|row| row.id == part.id).unwrap();
    assert_eq!(kept.description.as_deref(), Some(other.as_str()));
    assert_eq!(after.len(), 2);
}

#[tokio::test]
async fn money_amounts_that_add_up_past_the_client_limit_are_a_conflict_not_a_fault() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let (_, food) = first_category(&app, &token).await;
    // Each is the largest amount a client computes with; two of them are past it.
    let largest = -((1_i64 << 51) - 1);
    let mut made = Vec::new();
    for payee in ["Fernhill Market", "Lantern Cafe"] {
        let data = entry(&checking, payee, Some(&food), largest);
        made.push(id(&app.api_made("/transactions", &token, data).await));
    }
    let month = format!("/months/{}", month_text(first_of_month()));
    let refused = app.api_refused(Method::GET, &month, &token, None, StatusCode::CONFLICT);
    assert_eq!(refused.await, "conflict");

    // The list still reads, so the amount can be mended; then the month reads again.
    let page = app.api_get("/transactions", &token).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    let path = format!("/transactions/{}", made[1]);
    app.api_ok(Method::DELETE, &path, &token, None).await;
    let view = app.api_get(&month, &token).await;
    assert_eq!(view["summary"]["total_spent"], largest);
}

#[tokio::test]
async fn money_a_transfer_whose_other_side_is_reconciled_keeps_its_money() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let savings = account(&app, &token, "Savings", true).await;
    let mut transfer = entry(&checking, "", None, -2500);
    transfer["transfer_account_id"] = json!(savings);
    let sent = app
        .api_made("/transactions", &token, transfer.clone())
        .await;

    // The savings statement shows it arrived: cleared there, then reconciled.
    let in_savings = format!("/transactions?account_id={savings}");
    let arrived = id(&app.api_get(&in_savings, &token).await["items"][0]);
    let mut clear = entry(&savings, "", None, 2500);
    clear["transfer_account_id"] = json!(checking);
    clear["cleared"] = json!(true);
    let path = format!("/transactions/{arrived}");
    app.api_ok(Method::PUT, &path, &token, Some(clear)).await;
    let path = format!("/accounts/{savings}/reconciliations");
    let statement = Some(json!({"statement_balance": 2500}));
    let done = app.api_ok(Method::POST, &path, &token, statement).await;
    assert_eq!(done, json!({"reconciled_count": 1, "adjustment": 0}));

    // From the other account it can be neither deleted nor given another amount.
    let path = format!("/transactions/{}", id(&sent));
    let locked = StatusCode::CONFLICT;
    app.api_refused(
        Method::POST,
        &format!("{path}/ignore"),
        &token,
        None,
        locked,
    )
    .await;
    app.api_refused(Method::DELETE, &path, &token, None, locked)
        .await;
    let mut more = transfer.clone();
    more["amount"] = json!(-3000);
    app.api_refused(Method::PUT, &path, &token, Some(more), locked)
        .await;
    // Clearing its own side moves no money and is allowed.
    transfer["cleared"] = json!(true);
    let cleared = app.api_ok(Method::PUT, &path, &token, Some(transfer)).await;
    assert_eq!(cleared["cleared"], true);
    let page = app.api_get(&in_savings, &token).await;
    assert_eq!(page["items"][0]["amount"], 2500);
    assert_eq!(page["items"][0]["reconciled"], true);
}

#[tokio::test]
async fn ignoring_a_split_removes_its_spending_and_balance_then_restores_its_original_parts() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let (group, category) = first_category(&app, &token).await;
    let mut split = entry(&checking, "Fernhill Market", None, -1200);
    split["splits"] = json!([
        {"category_id":category,"amount":-900,"notes":"supplies"},
        {"category_id":null,"amount":-300,"notes":"delivery"}
    ]);
    let made = app.api_made("/transactions", &token, split).await;
    let tx = id(&made);
    let base = format!("/transactions/{tx}");
    let ignore = format!("{base}/ignore");
    let restore = format!("{base}/restore");
    let parts = stored_parts(&app, &token, &tx).await;
    let read = app.key(&token, true).await;
    app.api_refused(Method::POST, &ignore, &read, None, StatusCode::FORBIDDEN)
        .await;
    app.api_ok(Method::POST, &ignore, &token, None).await;
    app.api_ok(Method::POST, &ignore, &token, None).await;
    let hidden = app.api_get("/transactions/ignored", &read).await;
    assert_eq!(hidden["items"][0]["member_count"], 3);
    assert_eq!(hidden["items"][0]["id"], tx);
    assert_eq!(
        app.api_get("/transactions/summary", &token).await["count"],
        0
    );
    assert_eq!(
        find(&app.api_get("/accounts", &token).await, "id", &checking)["balance"],
        0
    );
    assert_eq!(spent(&app, &token, &group, &category).await, 0);
    assert!(stored_parts(&app, &token, &tx).await.is_empty());
    app.api_refused(Method::POST, &restore, &read, None, StatusCode::FORBIDDEN)
        .await;
    app.api_ok(Method::POST, &restore, &token, None).await;
    assert_eq!(stored_parts(&app, &token, &tx).await, parts);
    assert_eq!(app.api_get(&base, &token).await, made);
    assert_eq!(spent(&app, &token, &group, &category).await, -900);
    assert_eq!(
        find(&app.api_get("/accounts", &token).await, "id", &checking)["balance"],
        -1200
    );
    assert_eq!(
        app.api_get("/transactions/ignored", &read).await["items"],
        json!([])
    );
    app.api_ok(Method::DELETE, &base, &token, None).await;
    app.api_refused(Method::POST, &restore, &token, None, StatusCode::NOT_FOUND)
        .await;
}

#[tokio::test]
async fn ignored_transfer_restores_neither_half_after_a_peer_edits_one() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_, group) = app.uploaded(&token, HOME).await;
    let checking = account(&app, &token, "Checking", true).await;
    let savings = account(&app, &token, "Savings", true).await;
    let mut payment = entry(&checking, "", None, -5000);
    payment["transfer_account_id"] = json!(savings);
    let row = app.api_made("/transactions", &token, payment).await;
    let tx = id(&row);
    let peer = row["transfer_transaction_id"].as_str().unwrap();
    app.api_ok(
        Method::POST,
        &format!("/transactions/{tx}/ignore"),
        &token,
        None,
    )
    .await;
    let hidden = app.api_get("/transactions/ignored", &token).await;
    assert_eq!(hidden["items"][0]["member_count"], 2);
    let at = (Utc::now() + chrono::Duration::seconds(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let edited = envelope(
        &format!("{at}-0000-{NODE_A}"),
        "transactions",
        peer,
        "reconciled",
        "N:1",
    );
    app.synced(&token, &sync_request(HOME, &group, vec![edited]))
        .await;
    app.api_refused(
        Method::POST,
        &format!("/transactions/{tx}/restore"),
        &token,
        None,
        StatusCode::CONFLICT,
    )
    .await;
    assert_eq!(
        app.api_get("/transactions/summary", &token).await["count"],
        0
    );
    assert_eq!(
        app.api_get("/transactions/ignored", &token).await["items"],
        hidden["items"]
    );
}

#[tokio::test]
async fn ignoring_closes_both_sides_of_duplicate_findings_in_only_the_named_budget() {
    use fgbudget_orm::inbox_item::Kind;
    use fgbudget_queries::{NewInboxItem, count_open_inbox_items, open_inbox_item};
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true).await;
    let row = app
        .api_made(
            "/transactions",
            &token,
            entry(&checking, "Fernhill Market", None, -100),
        )
        .await;
    let tx = id(&row);
    let other_budget = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e11";
    app.uploaded(&token, other_budget).await;
    for budget in [HOME, other_budget] {
        for (kind, primary, other) in [
            (Kind::Categorize, tx.as_str(), ""),
            (Kind::Duplicate, "another", tx.as_str()),
            (Kind::Duplicate, tx.as_str(), "another"),
            (Kind::Receipt, "another", tx.as_str()),
        ] {
            let finding = NewInboxItem {
                file_id: budget.to_owned(),
                kind,
                transaction_id: primary.into(),
                other_id: other.into(),
                payload: "{}".into(),
            };
            open_inbox_item(&app.db, finding, Utc::now()).await.unwrap();
        }
    }
    app.api_ok(
        Method::POST,
        &format!("/transactions/{tx}/ignore?budget={HOME}"),
        &token,
        None,
    )
    .await;
    let here = count_open_inbox_items(&app.db, HOME).await.unwrap();
    assert_eq!((here.categorize, here.duplicates, here.receipts), (0, 0, 1));
    let there = count_open_inbox_items(&app.db, other_budget).await.unwrap();
    assert_eq!(
        (there.categorize, there.duplicates, there.receipts),
        (1, 2, 1)
    );
    let hidden = app
        .api_get(
            &format!("/transactions/ignored?budget={other_budget}"),
            &token,
        )
        .await;
    assert_eq!(hidden["items"], json!([]));
    app.api_refused(
        Method::POST,
        &format!("/transactions/{tx}/restore?budget={other_budget}"),
        &token,
        None,
        StatusCode::NOT_FOUND,
    )
    .await;
}

#[tokio::test]
async fn money_a_tracking_budget_shows_no_envelope_months_and_takes_no_month_writes() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let (_, food) = first_category(&app, &token).await;
    let month = month_text(first_of_month());

    // An Actual client's Settings > Budget type > Tracking: its months live in another table.
    let at = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let at = format!("{at}-0000-{NODE_A}");
    let tracking = envelope(&at, "preferences", "budgetType", "value", "S:tracking");
    app.synced(&token, &sync_request(HOME, &group, vec![tracking]))
        .await;

    let conflict = StatusCode::CONFLICT;
    let view = format!("/months/{month}");
    app.api_refused(Method::GET, &view, &token, None, conflict)
        .await;
    let cell = format!("/months/{month}/categories/{food}");
    let set = Some(json!({"budgeted": 500}));
    app.api_refused(Method::PATCH, &cell, &token, set, conflict)
        .await;
    let hold = format!("/months/{month}/hold");
    app.api_refused(Method::DELETE, &hold, &token, None, conflict)
        .await;
}
