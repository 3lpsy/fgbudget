//! The two bulk endpoints through the real router: one action for many transactions or inbox
//! items, written as one change. Every payee, category and amount is invented.

use crate::support;
use std::collections::BTreeMap;

use crate::support::api::{HOME, household, keys};
use crate::support::bridge::{capture, worker};
use crate::support::budget::sync_request;
use crate::support::{TestApp, three_users};
use axum::http::{Method, StatusCode};
use chrono::{TimeDelta, Utc};
use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_inbox::{DuplicatePair, ReceiptFacts, ReceiptLineFacts};
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const DENIED: StatusCode = StatusCode::FORBIDDEN;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const BULK: &str = "/transactions/bulk";
const INBOX_BULK: &str = "/inbox/bulk";
/// Cy's own budget, in the test about whose rows an id may name.
const OTHER: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c5e";

fn day(back: i64) -> String {
    let at = Utc::now() - TimeDelta::days(back);
    at.date_naive().format("%Y-%m-%d").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn account(app: &TestApp, token: &str, path: &str, name: &str) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made(path, token, data).await)
}

/// A category of a new group, by name.
async fn category(app: &TestApp, token: &str, name: &str) -> String {
    let group = json!({ "name": format!("{name} group") });
    let group = app.api_made("/category-groups", token, group).await;
    let data = json!({"group_id": group["id"], "name": name});
    id(&app.api_made("/categories", token, data).await)
}

/// A transaction a person entered, uncleared and without a category.
fn entry(account: &str, payee: &str, amount: i64) -> Value {
    json!({
        "date": day(1), "account_id": account, "payee_name": payee, "category_id": null,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    })
}

async fn entered(app: &TestApp, token: &str, account: &str, payee: &str, amount: i64) -> String {
    let data = entry(account, payee, amount);
    id(&app.api_made("/transactions", token, data).await)
}

async fn listed(app: &TestApp, token: &str) -> Vec<Value> {
    let page = app.api_get("/transactions?size=500", token).await;
    page["items"].as_array().unwrap().clone()
}

async fn row(app: &TestApp, token: &str, wanted: &str) -> Value {
    let rows = listed(app, token).await;
    let found = rows.iter().find(|row| row["id"] == wanted);
    found
        .unwrap_or_else(|| panic!("no transaction {wanted}"))
        .clone()
}

async fn bulk(app: &TestApp, token: &str, body: Value) -> Value {
    app.api_ok(Method::POST, BULK, token, Some(body)).await
}

fn skipped(pairs: &[(&str, &str)]) -> Value {
    let rows = pairs
        .iter()
        .map(|(id, reason)| json!({"id": id, "reason": reason}));
    Value::Array(rows.collect())
}

/// The inbox item about one transaction, if it is listed.
async fn item_of(app: &TestApp, token: &str, transaction: &str) -> Option<Value> {
    let inbox = app.api_get("/inbox", token).await;
    let items = inbox["items"].as_array().unwrap();
    let mut found = items.iter();
    found
        .find(|item| item["transaction"]["id"] == transaction)
        .cloned()
}

async fn item_id(app: &TestApp, token: &str, transaction: &str) -> String {
    let item = item_of(app, token, transaction).await;
    id(&item.unwrap_or_else(|| panic!("no inbox item for {transaction}")))
}

fn emits(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|line| line.contains("sync.emit"))
        .count()
}

#[tokio::test]
async fn bulk_categorize_files_five_named_rows_in_one_batch_and_skips_what_it_may_not_touch() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_, group) = app.uploaded(&token, HOME).await;
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let savings = account(&app, &token, "/accounts", "Savings").await;
    let card = account(&app, &token, "/accounts", "Card").await;
    let food = category(&app, &token, "Groceries").await;

    let mut plain = Vec::new();
    for amount in [-1200, -3400, -560] {
        plain.push(entered(&app, &token, &checking, "Pelican Grocery", amount).await);
    }
    let mut moved = entry(&checking, "", -5000);
    moved["transfer_account_id"] = json!(savings);
    let transfer = id(&app.api_made("/transactions", &token, moved).await);
    let mut locked = entry(&card, "Lantern Cafe", -700);
    locked["cleared"] = json!(true);
    let locked = id(&app.api_made("/transactions", &token, locked).await);
    let path = format!("/accounts/{card}/reconciliations");
    let statement = Some(json!({"statement_balance": -700}));
    let done = app.api_ok(Method::POST, &path, &token, statement).await;
    assert_eq!(done["reconciled_count"], 1);
    let payee = row(&app, &token, &plain[0]).await["payee_id"].clone();

    let mut changes = sync_request(HOME, &group, Vec::new());
    let initial = app.synced(&token, &changes).await;
    changes.since = initial.messages.last().unwrap().timestamp.clone();
    let ids = json!([
        plain[0],
        plain[1],
        plain[2],
        transfer,
        locked,
        plain[0],
        "no-such-row"
    ]);
    let body = json!({"ids": ids, "action": {"type": "set_category", "category_id": food}});
    let (captured, guard) = capture();
    let answer = bulk(&app, &token, body.clone()).await;
    assert_eq!(emits(&captured.lines()), 1, "one budget write");
    assert_eq!(
        keys(&answer),
        ["applied", "common_payee", "previous", "skipped"]
    );
    assert_eq!(answer["applied"], 3);
    let left = [
        (transfer.as_str(), "transfer"),
        (locked.as_str(), "reconciled"),
        ("no-such-row", "not_found"),
    ];
    assert_eq!(answer["skipped"], skipped(&left));
    let was: Vec<Value> = plain
        .iter()
        .map(|id| json!({"id": id, "category_id": null, "payee_id": payee, "cleared": false}))
        .collect();
    assert_eq!(answer["previous"], Value::Array(was));
    assert_eq!(
        answer["common_payee"],
        json!({"id": payee, "name": "Pelican Grocery"})
    );
    let written = app.synced(&token, &changes).await;
    let mut categories = BTreeMap::<String, Vec<String>>::new();
    for envelope in &written.messages {
        let message =
            fgbudget_sync_proto::decode::<fgbudget_sync_proto::Message>(&envelope.content).unwrap();
        assert_eq!(
            (message.dataset.as_str(), message.column.as_str()),
            ("transactions", "category")
        );
        categories
            .entry(message.row)
            .or_default()
            .push(message.value);
    }
    let expected: BTreeMap<_, _> = plain
        .iter()
        .map(|id| (id.clone(), vec!["0:".to_owned(), format!("S:{food}")]))
        .collect();
    assert_eq!(categories, expected);
    changes.since = written.messages.last().unwrap().timestamp.clone();

    // Sent again it holds as it is: the same count, and nothing more is written.
    let again = bulk(&app, &token, body).await;
    assert_eq!(
        (&again["applied"], &again["skipped"]),
        (&json!(3), &answer["skipped"])
    );
    assert_eq!(again["previous"][0]["category_id"], food);
    assert_eq!(emits(&captured.lines()), 1, "a second write");
    assert!(app.synced(&token, &changes).await.messages.is_empty());
    drop(guard);
    for filed in &plain {
        assert_eq!(row(&app, &token, filed).await["category_id"], food);
    }
    for left in [&transfer, &locked] {
        assert_eq!(row(&app, &token, left).await["category_id"], Value::Null);
    }
}

#[tokio::test]
async fn bulk_restore_writes_back_the_fields_previous_held_and_only_those_sent() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let pets = category(&app, &token, "Pets").await;
    let mut vet = entry(&checking, "Harbor Vet", -4000);
    vet["category_id"] = json!(pets);
    let vet = id(&app.api_made("/transactions", &token, vet).await);
    let grocer = entered(&app, &token, &checking, "Pelican Grocery", -1234).await;

    let ids = json!([vet, grocer]);
    let set = json!({"ids": ids, "action": {"type": "set_category", "category_id": food}});
    let answer = bulk(&app, &token, set).await;
    assert_eq!(answer["applied"], 2);
    // Two payees: nothing to offer a rule for.
    assert_eq!(answer["common_payee"], Value::Null);
    assert_eq!(answer["previous"][0]["category_id"], pets);
    assert_eq!(answer["previous"][1]["category_id"], Value::Null);

    let undo = json!({"action": {"type": "restore", "rows": answer["previous"]}});
    let undone = bulk(&app, &token, undo).await;
    let nothing = json!({"applied": 2, "skipped": [], "previous": [], "common_payee": null});
    assert_eq!(undone, nothing);
    assert_eq!(row(&app, &token, &vet).await["category_id"], pets);
    assert_eq!(row(&app, &token, &grocer).await["category_id"], Value::Null);

    // One field sent, one field written; a category that is gone leaves its row alone.
    let rows = json!([
        {"id": vet, "cleared": true},
        {"id": grocer, "category_id": "no-such-category", "cleared": true},
    ]);
    let partial = bulk(
        &app,
        &token,
        json!({"action": {"type": "restore", "rows": rows}}),
    )
    .await;
    assert_eq!(partial["applied"], 1);
    assert_eq!(partial["skipped"], skipped(&[(grocer.as_str(), "stale")]));
    let vet_now = row(&app, &token, &vet).await;
    assert_eq!(
        (&vet_now["cleared"], &vet_now["category_id"]),
        (&json!(true), &json!(pets))
    );
    assert_eq!(row(&app, &token, &grocer).await["cleared"], false);
    // A restore names its rows itself.
    let both = json!({"ids": [vet], "action": {"type": "restore", "rows": [{"id": vet}]}});
    app.api_refused(Method::POST, BULK, &token, Some(both), BAD)
        .await;
}

#[tokio::test]
async fn bulk_payee_cleared_and_delete_apply_to_many_and_leave_a_closed_account_alone() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let savings = account(&app, &token, "/accounts", "Savings").await;
    let old = account(&app, &token, "/accounts", "Old").await;
    let first = entered(&app, &token, &checking, "Pelican Grocery", -1200).await;
    let second = entered(&app, &token, &checking, "PELICAN GROC 0042", -3400).await;
    let mut moved = entry(&checking, "", -5000);
    moved["transfer_account_id"] = json!(savings);
    let transfer = id(&app.api_made("/transactions", &token, moved).await);
    let shut = entered(&app, &token, &old, "Lantern Cafe", -500).await;
    entered(&app, &token, &old, "Lantern Cafe", 500).await;
    let path = format!("/accounts/{old}/close");
    let nowhere = Some(json!({"transfer_account_id": null}));
    app.api_ok(Method::POST, &path, &token, nowhere).await;

    let ids = json!([first, second, transfer, shut]);
    let name = json!({"type": "set_payee", "payee_name": "Fernhill Market"});
    let (captured, guard) = capture();
    let answer = bulk(&app, &token, json!({"ids": ids, "action": name})).await;
    // The new payee and both rows travel in the one write.
    assert_eq!(emits(&captured.lines()), 1, "one budget write");
    drop(guard);
    assert_eq!(answer["applied"], 2);
    let left = [
        (transfer.as_str(), "transfer"),
        (shut.as_str(), "closed_account"),
    ];
    assert_eq!(answer["skipped"], skipped(&left));
    assert_eq!(answer["common_payee"], Value::Null);
    let (one, two) = (
        row(&app, &token, &first).await,
        row(&app, &token, &second).await,
    );
    assert_eq!(one["payee_name"], "Fernhill Market");
    assert_eq!(one["payee_id"], two["payee_id"]);
    let payees = app.api_get("/payees", &token).await;
    let made = payees.as_array().unwrap().iter();
    assert_eq!(
        made.filter(|payee| payee["name"] == "Fernhill Market")
            .count(),
        1
    );
    // A name no payee can have refuses the call before anything is written.
    let bad = json!({"ids": [first], "action": {"type": "set_payee", "payee_name": "two\nlines"}});
    app.api_refused(Method::POST, BULK, &token, Some(bad), BAD)
        .await;

    let clear = json!({"type": "set_cleared", "cleared": true});
    let ids = json!([first, transfer, shut]);
    let cleared = bulk(&app, &token, json!({"ids": ids, "action": clear})).await;
    assert_eq!(cleared["applied"], 2);
    assert_eq!(
        cleared["skipped"],
        skipped(&[(shut.as_str(), "closed_account")])
    );
    assert_eq!(
        cleared["previous"][1],
        json!({
            "id": transfer, "category_id": null, "payee_id": null, "cleared": false,
        })
    );
    for now_cleared in [&first, &transfer] {
        assert_eq!(row(&app, &token, now_cleared).await["cleared"], true);
    }
    assert_eq!(row(&app, &token, &second).await["cleared"], false);

    // A transfer goes with its other side, named or not; a row in a closed account stays.
    let other_side = listed(&app, &token).await;
    let other_side = other_side.iter().find(|row| row["account_id"] == savings);
    let other_side = id(other_side.unwrap());
    let ids = json!([first, transfer, other_side, shut]);
    let gone = bulk(
        &app,
        &token,
        json!({"ids": ids, "action": {"type": "delete"}}),
    )
    .await;
    assert_eq!(gone["applied"], 3);
    assert_eq!(
        gone["skipped"],
        skipped(&[(shut.as_str(), "closed_account")])
    );
    assert_eq!(gone["previous"], json!([]));
    let kept: Vec<String> = listed(&app, &token).await.iter().map(id).collect();
    // What stays: the untouched row and the closed account's two.
    assert_eq!(kept.len(), 3, "{kept:?}");
    assert!(kept.contains(&second) && kept.contains(&shut), "{kept:?}");
    assert!(!kept.contains(&first) && !kept.contains(&transfer) && !kept.contains(&other_side));
}

#[tokio::test]
async fn bulk_cap_and_filter_more_than_the_cap_is_refused_and_a_filter_names_what_it_matches() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    app.set_bulk_max_items(2);
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let hidden = category(&app, &token, "Old hobby").await;
    let path = format!("/categories/{hidden}");
    app.api_ok(Method::PATCH, &path, &token, Some(json!({"hidden": true})))
        .await;
    let mut rows = Vec::new();
    for payee in ["Pelican Grocery", "Pelican Grocery", "Harbor Vet"] {
        rows.push(entered(&app, &token, &checking, payee, -1000).await);
    }
    let file = |category: &str| json!({"type": "set_category", "category_id": category});

    let three = json!({"ids": rows, "action": file(&food)});
    let code = app.api_refused(Method::POST, BULK, &token, Some(three), BAD);
    assert_eq!(code.await, "invalid");
    // Every row matches the empty filter: 409, with the count in words.
    let all = json!({"filter": {}, "action": file(&food)});
    let reply = app.api(Method::POST, BULK, Some(&token), Some(all)).await;
    assert_eq!(reply.status, CONFLICT, "{}", reply.body);
    let errors = reply.json()["errors"].take();
    let first = errors.as_object().unwrap().values().next().unwrap().clone();
    assert_eq!(first[0]["code"], "conflict");
    assert!(
        first[0]["message"]
            .as_str()
            .unwrap()
            .starts_with("3 transactions"),
        "{first}"
    );
    // A category nobody can see, one that does not exist, no rows and both ways of naming.
    for body in [
        json!({"ids": [rows[0]], "action": file(&hidden)}),
        json!({"ids": [rows[0]], "action": file("no-such-category")}),
        json!({"ids": [], "action": file(&food)}),
        json!({"action": file(&food)}),
        json!({"ids": [rows[0]], "filter": {}, "action": file(&food)}),
        json!({"ids": [rows[0]], "action": {"type": "set_category"}}),
        json!({"ids": [rows[0]], "action": {"type": "explode"}}),
    ] {
        let label = body.to_string();
        let reply = app.api(Method::POST, BULK, Some(&token), Some(body)).await;
        assert_eq!(reply.status, BAD, "{label}: {}", reply.body);
    }
    assert!(
        listed(&app, &token)
            .await
            .iter()
            .all(|row| row["category_id"].is_null())
    );

    // An id sent twice counts once, and a filter is the rows the list would show for it.
    let twice = json!({"ids": [rows[2], rows[2], rows[0]], "action": file(&food)});
    assert_eq!(bulk(&app, &token, twice).await["applied"], 2);
    let filter = json!({"uncategorized": true, "search": "pelican"});
    let matched = bulk(
        &app,
        &token,
        json!({"filter": filter, "action": file(&food)}),
    )
    .await;
    assert_eq!(matched["applied"], 1);
    assert_eq!(matched["previous"][0]["id"], rows[1]);
    assert!(
        listed(&app, &token)
            .await
            .iter()
            .all(|row| row["category_id"] == food)
    );
}

#[tokio::test]
async fn bulk_authz_a_read_only_key_is_refused_and_another_budgets_ids_are_not_found() {
    let app = TestApp::new().await;
    let (_ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    app.uploaded(&cy, OTHER).await;
    let home = |path: &str| format!("{path}?budget={HOME}");
    let other = |path: &str| format!("{path}?budget={OTHER}");
    let checking = account(&app, &bo, &home("/accounts"), "Checking").await;
    let data = entry(&checking, "Pelican Grocery", -1200);
    let bos = id(&app.api_made(&home("/transactions"), &bo, data).await);

    let delete = json!({"ids": [bos], "action": {"type": "delete"}});
    let key = app.key(&bo, true).await;
    for path in [BULK, INBOX_BULK] {
        let path = home(path);
        let refused = app.api_refused(Method::POST, &path, &key, Some(delete.clone()), DENIED);
        assert_eq!(refused.await, "unauthorized", "{path}");
    }
    // Cy may not open bo's budget, and in her own his id names nothing.
    let path = home(BULK);
    let stranger = app.api(Method::POST, &path, Some(&cy), Some(delete.clone()));
    assert_eq!(stranger.await.status, StatusCode::NOT_FOUND);
    let answer = app
        .api_ok(Method::POST, &other(BULK), &cy, Some(delete))
        .await;
    assert_eq!(answer["applied"], 0);
    assert_eq!(answer["skipped"], skipped(&[(bos.as_str(), "not_found")]));
    let rows = app.api_get(&home("/transactions"), &bo).await;
    assert_eq!(rows["items"].as_array().unwrap().len(), 1);
    assert_eq!(rows["items"][0]["id"], bos);
}

#[tokio::test]
async fn bulk_inbox_accept_and_categorize_file_many_items_with_one_rule_per_payee() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let bridge = worker(&app, false, Some(&model));
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let pets = category(&app, &token, "Pets").await;
    let says = |category: &str, confidence: u8| {
        let reply =
            json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
        model.reply("category_choice", reply);
    };
    says(&food, 92);
    let grocer = entered(&app, &token, &checking, "Pelican Grocery", -1234).await;
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    says(&pets, 40);
    let vet = entered(&app, &token, &checking, "Harbor Vet", -4000).await;
    let vet_again = entered(&app, &token, &checking, "Harbor Vet", -2500).await;
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    let sure = item_id(&app, &token, &grocer).await;
    let unsure = item_id(&app, &token, &vet).await;
    let unsure_again = item_id(&app, &token, &vet_again).await;

    let ids = json!([sure, unsure, "no-such-item", sure]);
    let body = json!({"ids": ids, "action": {"type": "accept"}});
    let accepted = app
        .api_ok(Method::POST, INBOX_BULK, &token, Some(body.clone()))
        .await;
    assert_eq!(keys(&accepted), ["applied", "counts", "rules", "skipped"]);
    assert_eq!(accepted["rules"], json!({"made": [], "moved": []}));
    assert_eq!(accepted["applied"], 1);
    let left = [
        (unsure.as_str(), "no_suggestion"),
        ("no-such-item", "not_found"),
    ];
    assert_eq!(accepted["skipped"], skipped(&left));
    let two = json!({"total": 2, "categorize": 2, "receipts": 0, "duplicates": 0});
    assert_eq!(accepted["counts"], two);
    assert_eq!(row(&app, &token, &grocer).await["category_id"], food);
    // Answered once: the same request finds nothing left of it to take.
    let again = app
        .api_ok(Method::POST, INBOX_BULK, &token, Some(body))
        .await;
    assert_eq!(again["applied"], 0);
    assert_eq!(
        again["skipped"][0],
        json!({"id": sure, "reason": "not_found"})
    );

    let file = json!({"type": "categorize", "category_id": pets, "always": true});
    let body = json!({"ids": [unsure, unsure_again], "action": file});
    let (captured, guard) = capture();
    let filed = app
        .api_ok(Method::POST, INBOX_BULK, &token, Some(body))
        .await;
    assert_eq!(emits(&captured.lines()), 1, "one budget write");
    drop(guard);
    let none = json!({"total": 0, "categorize": 0, "receipts": 0, "duplicates": 0});
    assert_eq!(
        (&filed["applied"], &filed["skipped"]),
        (&json!(2), &json!([]))
    );
    assert_eq!(filed["counts"], none);
    for filed in [&vet, &vet_again] {
        assert_eq!(row(&app, &token, filed).await["category_id"], pets);
    }
    // Two items of one payee make its rule once, and the answer names it.
    let rules = app.api_get("/rules", &token).await;
    assert_eq!(rules.as_array().unwrap().len(), 1, "{rules}");
    let made = json!({"made": [rules[0]["id"]], "moved": []});
    assert_eq!(filed["rules"], made);
    let unknown = json!({"type": "categorize", "category_id": "no-such-category"});
    let body = json!({"ids": [sure], "action": unknown});
    app.api_refused(Method::POST, INBOX_BULK, &token, Some(body), BAD)
        .await;
}

#[tokio::test]
async fn bulk_inbox_accept_always_moves_and_makes_rules_for_two_categories_in_one_write() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let bridge = worker(&app, false, Some(&model));
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let pets = category(&app, &token, "Pets").await;
    let gifts = category(&app, &token, "Gifts").await;
    let mut opened = Vec::new();
    for (payee, category, confidence) in [
        ("Kiln and Clay", &food, 92),
        ("Kiln and Clay", &pets, 92),
        ("Harbor Vet", &pets, 92),
    ] {
        let reply = json!({
            "category": category, "confidence": confidence, "reason": "Like before",
        });
        model.reply("category_choice", reply);
        opened.push(entered(&app, &token, &checking, payee, -1500).await);
        bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    }
    let mut items = Vec::new();
    for transaction in &opened {
        items.push(item_id(&app, &token, transaction).await);
    }
    // Made after the items opened, so it filed none of them.
    let kiln = row(&app, &token, &opened[0]).await["payee_id"].clone();
    let rule = json!({
        "match": "all",
        "conditions": [{"field": "payee", "op": "is", "value": kiln}],
        "actions": [
            {"field": "category", "value": gifts},
            {"field": "cleared", "value": "true"},
        ],
    });
    let rule = id(&app.api_made("/rules", &token, rule).await);

    // Sure of two categories for one payee: refused, and nothing is written.
    let accept = json!({"type": "accept", "always": true});
    let body = json!({"ids": [items[0], items[1]], "action": accept});
    app.api_refused(Method::POST, INBOX_BULK, &token, Some(body), BAD)
        .await;
    let counts = app.api_get("/inbox/counts", &token).await;
    assert_eq!(counts["categorize"], 3);
    for transaction in &opened {
        assert_eq!(
            row(&app, &token, transaction).await["category_id"],
            Value::Null
        );
    }

    // The kiln item sure of Groceries and the vet's sure of Pets: one write for both.
    let body = json!({"ids": [items[0], items[2]], "action": accept});
    let (captured, guard) = capture();
    let filed = app
        .api_ok(Method::POST, INBOX_BULK, &token, Some(body))
        .await;
    assert_eq!(
        emits(&captured.lines()),
        1,
        "rules and filings in one write"
    );
    drop(guard);
    assert_eq!(filed["applied"], 2);
    assert_eq!(filed["counts"]["categorize"], 1);
    let moved = json!([{"id": rule, "category_id": gifts}]);
    assert_eq!(filed["rules"]["moved"], moved);
    let made = filed["rules"]["made"].as_array().unwrap().clone();
    assert_eq!(made.len(), 1, "the vet's rule");
    // The kiln rule now files Groceries and keeps its other action; none stands beside it.
    let rules = app.api_get("/rules", &token).await;
    let rules = rules.as_array().unwrap();
    assert_eq!(rules.len(), 2, "{rules:?}");
    let kept = rules.iter().find(|listed| listed["id"] == rule).unwrap();
    let actions = json!([
        {"field": "category", "value": food},
        {"field": "cleared", "value": "true"},
    ]);
    assert_eq!(kept["actions"], actions);
    assert!(rules.iter().any(|listed| listed["id"] == made[0]));
}

#[tokio::test]
async fn bulk_inbox_keep_both_and_dismiss_close_items_that_the_next_pass_does_not_reopen() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bridge = worker(&app, false, None);
    app.set_bridge(bridge.clone());
    let inbox = bridge.inbox();
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let pets = category(&app, &token, "Pets").await;
    let lone = entered(&app, &token, &checking, "Lantern Cafe", -900).await;
    inbox.maintain(HOME, Utc::now()).await.unwrap();
    let asked = item_id(&app, &token, &lone).await;

    let mut pairs = Vec::new();
    for amount in [-4500, -7000] {
        let mut bank = entry(&checking, "Harbor Vet", amount);
        bank["category_id"] = json!(pets);
        let bank = id(&app.api_made("/transactions", &token, bank).await);
        let mut typed = entry(&checking, "Harbor Vet", amount + 500);
        typed["category_id"] = json!(pets);
        let typed = id(&app.api_made("/transactions", &token, typed).await);
        pairs.push(DuplicatePair {
            bank_transaction: bank,
            entered_transaction: typed,
            is_transfer: false,
        });
    }
    let opened = inbox.open_duplicates(HOME, &pairs, Utc::now()).await;
    assert_eq!(opened.unwrap(), 2);
    let mut charge = entry(&checking, "Fernhill Market", -1234);
    charge["category_id"] = json!(pets);
    let charge = id(&app.api_made("/transactions", &token, charge).await);
    let facts = ReceiptFacts {
        receipt_id: "receipt-0".to_owned(),
        merchant: "Fernhill Market".to_owned(),
        reference: None,
        lines: vec![ReceiptLineFacts {
            description: "Oat milk".to_owned(),
            amount: 1234,
        }],
        total: 1234,
    };
    let opened = inbox.open_receipt(HOME, &charge, facts, Utc::now()).await;
    assert!(opened.unwrap());
    let first = item_id(&app, &token, &pairs[0].bank_transaction).await;
    let second = item_id(&app, &token, &pairs[1].bank_transaction).await;
    let receipt = item_id(&app, &token, &charge).await;

    let body = json!({"ids": [first, asked, receipt], "action": {"type": "keep_both"}});
    let kept = app
        .api_ok(Method::POST, INBOX_BULK, &token, Some(body))
        .await;
    assert_eq!(kept["applied"], 1);
    let left = [
        (asked.as_str(), "wrong_kind"),
        (receipt.as_str(), "wrong_kind"),
    ];
    assert_eq!(kept["skipped"], skipped(&left));
    assert_eq!(kept["counts"]["total"], 3);

    let body = json!({"ids": [second, asked, receipt], "action": {"type": "dismiss"}});
    let (captured, guard) = capture();
    let dismissed = app
        .api_ok(Method::POST, INBOX_BULK, &token, Some(body))
        .await;
    // Closing asks nothing of the budget.
    assert_eq!(emits(&captured.lines()), 0, "a budget write");
    drop(guard);
    let none = json!({"total": 0, "categorize": 0, "receipts": 0, "duplicates": 0});
    assert_eq!(
        dismissed,
        json!({"applied": 3, "skipped": [], "counts": none, "rules": {"made": [], "moved": []}})
    );
    assert_eq!(row(&app, &token, &lone).await["category_id"], Value::Null);
    assert_eq!(listed(&app, &token).await.len(), 6);

    // The worker's next pass still finds `lone` uncategorized and leaves the question closed,
    // and the pairs a person called two purchases open no item again.
    let pass = inbox.maintain(HOME, Utc::now()).await.unwrap();
    assert_eq!((pass.opened, pass.closed), (0, 0), "{pass:?}");
    let reopened = inbox.open_duplicates(HOME, &pairs, Utc::now()).await;
    assert_eq!(reopened.unwrap(), 0);
    assert_eq!(app.api_get("/inbox/counts", &token).await, none);
    assert!(item_of(&app, &token, &lone).await.is_none());
}

#[tokio::test]
async fn bulk_categorized_transactions_leave_the_inbox_at_once_and_an_inbox_that_is_off_refuses() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let accept = json!({"ids": ["any"], "action": {"type": "accept"}});
    let off = app.api_refused(Method::POST, INBOX_BULK, &token, Some(accept), CONFLICT);
    assert_eq!(off.await, "feature-disabled");

    let bridge = worker(&app, false, None);
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let first = entered(&app, &token, &checking, "Pelican Grocery", -1200).await;
    let second = entered(&app, &token, &checking, "Fernhill Market", -3400).await;
    let third = entered(&app, &token, &checking, "Harbor Vet", -4000).await;
    let pass = bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    assert_eq!(pass.opened, 3);

    let file = json!({"type": "set_category", "category_id": food});
    let answer = bulk(
        &app,
        &token,
        json!({"ids": [first, second], "action": file}),
    )
    .await;
    assert_eq!(answer["applied"], 2);
    // No pass ran in between: the two items closed with the request itself.
    let one = json!({"total": 1, "categorize": 1, "receipts": 0, "duplicates": 0});
    assert_eq!(app.api_get("/inbox/counts", &token).await, one);
    assert!(item_of(&app, &token, &third).await.is_some());
    let pass = bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    assert_eq!((pass.opened, pass.closed), (0, 0), "{pass:?}");
    assert_eq!(app.api_get("/inbox/counts", &token).await, one);
    assert!(item_of(&app, &token, &first).await.is_none());
}

#[tokio::test]
async fn single_put_delete_and_bulk_delete_close_the_inbox_item_in_the_same_request() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bridge = worker(&app, false, None);
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "/accounts", "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let filed = entered(&app, &token, &checking, "Pelican Grocery", -1200).await;
    let kept = entered(&app, &token, &checking, "Fernhill Market", -3400).await;
    let gone = entered(&app, &token, &checking, "Harbor Vet", -4000).await;
    let swept = entered(&app, &token, &checking, "Quay Bakery", -700).await;
    let pass = bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    assert_eq!(pass.opened, 4);
    let counts =
        |open: u32| json!({"total": open, "categorize": open, "receipts": 0, "duplicates": 0});

    // An edit that leaves the row without a category keeps its question.
    let mut same = entry(&checking, "Fernhill Market", -3500);
    let path = format!("/transactions/{kept}");
    app.api_ok(Method::PUT, &path, &token, Some(same.clone()))
        .await;
    assert_eq!(app.api_get("/inbox/counts", &token).await, counts(4));

    same = entry(&checking, "Pelican Grocery", -1200);
    same["category_id"] = json!(food);
    let path = format!("/transactions/{filed}");
    app.api_ok(Method::PUT, &path, &token, Some(same)).await;
    assert_eq!(app.api_get("/inbox/counts", &token).await, counts(3));
    assert!(item_of(&app, &token, &filed).await.is_none());

    let path = format!("/transactions/{gone}");
    app.api_ok(Method::DELETE, &path, &token, None).await;
    assert_eq!(app.api_get("/inbox/counts", &token).await, counts(2));

    let answer = bulk(
        &app,
        &token,
        json!({"ids": [swept], "action": {"type": "delete"}}),
    )
    .await;
    assert_eq!(answer["applied"], 1);
    assert_eq!(app.api_get("/inbox/counts", &token).await, counts(1));
    assert!(item_of(&app, &token, &kept).await.is_some());
    // The next pass has nothing left to close.
    let pass = bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    assert_eq!((pass.opened, pass.closed), (0, 0), "{pass:?}");
}
