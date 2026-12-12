//! What the web UI manages through fgbudget's own API beyond entering data: a new budget, a
//! month's hold, deleting categories, closing accounts and merging payees.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, find, household, keys};
use crate::support::budget::{Downloaded, sync_request};
use axum::http::{Method, StatusCode};
use chrono::Utc;
use fgbudget_actual_orm::account;
use sea_orm::EntityTrait;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const MISSING: StatusCode = StatusCode::NOT_FOUND;
const CONFLICT: StatusCode = StatusCode::CONFLICT;

fn today() -> String {
    Utc::now().date_naive().format("%Y-%m-%d").to_string()
}

fn this_month() -> String {
    Utc::now().date_naive().format("%Y-%m").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn account(app: &TestApp, token: &str, name: &str, balance: i64) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": true, "starting_balance": balance,
    });
    id(&app.api_made("/accounts", token, data).await)
}

async fn group(app: &TestApp, token: &str, name: &str) -> String {
    let data = json!({ "name": name });
    id(&app.api_made("/category-groups", token, data).await)
}

async fn category(app: &TestApp, token: &str, group: &str, name: &str) -> String {
    let data = json!({"group_id": group, "name": name});
    id(&app.api_made("/categories", token, data).await)
}

async fn spend(
    app: &TestApp,
    token: &str,
    account: &str,
    payee: &str,
    category: &str,
    amount: i64,
) -> Value {
    let data = json!({
        "date": today(), "account_id": account, "payee_name": payee, "category_id": category,
        "amount": amount, "notes": "", "cleared": true, "transfer_account_id": null,
        "splits": [],
    });
    app.api_made("/transactions", token, data).await
}

#[tokio::test]
async fn about_is_public_and_says_whether_this_is_a_development_server() {
    let mut app = TestApp::new().await;
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(about.status, StatusCode::OK);
    let about = about.json()["data"].take();
    assert_eq!(
        keys(&about),
        ["dev_mode", "features", "locale", "version", "views"]
    );
    assert_eq!(about["dev_mode"], false);
    assert!(!about["version"].as_str().unwrap().is_empty());
    app.set_dev_mode(true);
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(about.json()["data"]["dev_mode"], true);
}

#[tokio::test]
async fn a_new_budget_belongs_to_its_maker_and_is_a_file_a_client_can_sync() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    assert_eq!(app.api_get("/session", &token).await["budgets"], json!([]));
    let made = app
        .api_made("/budgets", &token, json!({"name": " Home "}))
        .await;
    assert_eq!(
        keys(&made),
        ["can_manage", "id", "is_default", "name", "owner"]
    );
    assert_eq!(made["can_manage"], true);
    assert_eq!(made["name"], "Home");
    assert_eq!(made["owner"]["display_name"], "Ada Example");
    // The only budget she may open is the one a request without `budget=` means.
    assert_eq!(made["is_default"], true);
    let session = app.api_get("/session", &token).await;
    assert_eq!(session["budgets"], json!([made]));
    assert_eq!(session["budget"]["id"], made["id"]);

    let post = Method::POST;
    let again = Some(json!({"name": "home"}));
    let clash = app.api_refused(post.clone(), "/budgets", &token, again, CONFLICT);
    assert_eq!(clash.await, "conflict");
    for name in ["", "   "] {
        let blank = Some(json!({ "name": name }));
        app.api_refused(post.clone(), "/budgets", &token, blank, BAD)
            .await;
    }
    let key = app.key(&token, true).await;
    let other = Some(json!({"name": "Cabin"}));
    app.api_refused(post, "/budgets", &key, other, StatusCode::FORBIDDEN)
        .await;

    // It works as any budget does, and an Actual client downloads and syncs it.
    let wallet = account(&app, &token, "Wallet", 0).await;
    let file_id = made["id"].as_str().unwrap();
    let file = Downloaded::open(&app.download(&token, file_id).await.body).await;
    assert_eq!(file.account_name(&wallet).await.as_deref(), Some("Wallet"));
    let listed = app.get("/sync/list-user-files", Some(&token)).await.json();
    let listed = find(&listed["data"], "fileId", file_id);
    assert_eq!(listed["name"], "Home");
    let group_id = listed["groupId"].as_str().unwrap();
    let answer = app
        .synced(&token, &sync_request(file_id, group_id, Vec::new()))
        .await;
    assert!(!answer.messages.is_empty());

    // Someone else may use the name: it is theirs to give.
    let (_, bo, _) = support::three_users(&app).await;
    app.api_made("/budgets", &bo, json!({"name": "Home"})).await;
}

#[tokio::test]
async fn a_month_holds_what_it_is_told_to_and_no_more_than_it_has() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", 0).await;
    let month = this_month();
    let view = app.api_get(&format!("/months/{month}"), &token).await;
    let paycheck = id(&view["income"]["categories"][0]);
    spend(
        &app,
        &token,
        &checking,
        "Brightwater Mill",
        &paycheck,
        50_000,
    )
    .await;
    let figures = |view: Value| {
        let summary = &view["summary"];
        (
            summary["held"].as_i64().unwrap(),
            summary["to_budget"].as_i64().unwrap(),
        )
    };
    let path = format!("/months/{month}");
    assert_eq!(figures(app.api_get(&path, &token).await), (0, 50_000));

    let hold = format!("/months/{month}/hold");
    let put = Method::PUT;
    let done = app.api_ok(put.clone(), &hold, &token, Some(json!({"amount": 30_000})));
    assert!(done.await.is_null());
    assert_eq!(figures(app.api_get(&path, &token).await), (30_000, 20_000));
    // The amount replaces what was held; it is not added to it.
    for amount in [10_000, 10_000, 50_000, 20_000] {
        let data = Some(json!({ "amount": amount }));
        app.api_ok(put.clone(), &hold, &token, data).await;
        let expected = (amount, 50_000 - amount);
        assert_eq!(figures(app.api_get(&path, &token).await), expected);
    }
    app.api_ok(put.clone(), &hold, &token, Some(json!({"amount": 50_000})))
        .await;
    for amount in [50_001, 0, -5] {
        let data = Some(json!({ "amount": amount }));
        app.api_refused(put.clone(), &hold, &token, data, BAD).await;
    }
    assert!(
        app.api_ok(Method::DELETE, &hold, &token, None)
            .await
            .is_null()
    );
    assert_eq!(figures(app.api_get(&path, &token).await), (0, 50_000));
    // Nothing held is nothing to release.
    app.api_ok(Method::DELETE, &hold, &token, None).await;
    let far = Some(json!({"amount": 1}));
    app.api_refused(put, "/months/2999-01/hold", &token, far, BAD)
        .await;
}

#[tokio::test]
async fn a_deleted_category_hands_its_transactions_to_the_one_named() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", 0).await;
    let food = group(&app, &token, "Food").await;
    let dining = category(&app, &token, &food, "Dining").await;
    let snacks = category(&app, &token, &food, "Snacks").await;
    let treats = category(&app, &token, &food, "Treats").await;
    let first = spend(&app, &token, &checking, "Lantern Cafe", &snacks, -700).await;
    let second = spend(&app, &token, &checking, "Lantern Cafe", &treats, -300).await;
    let month = this_month();
    let view = app.api_get(&format!("/months/{month}"), &token).await;
    let paycheck = id(&view["income"]["categories"][0]);

    let delete = Method::DELETE;
    let path = format!("/categories/{snacks}");
    let to_income = format!("{path}?move_to={paycheck}");
    app.api_refused(delete.clone(), &to_income, &token, None, BAD)
        .await;
    let to_itself = format!("{path}?move_to={snacks}");
    app.api_refused(delete.clone(), &to_itself, &token, None, BAD)
        .await;
    let nowhere = format!("{path}?move_to=no-such");
    app.api_refused(delete.clone(), &nowhere, &token, None, MISSING)
        .await;
    let extra = format!("{path}?colour=red");
    app.api_refused(delete.clone(), &extra, &token, None, BAD)
        .await;

    let moved = format!("{path}?move_to={dining}");
    assert!(
        app.api_ok(delete.clone(), &moved, &token, None)
            .await
            .is_null()
    );
    app.api_refused(delete.clone(), &path, &token, None, MISSING)
        .await;
    let listed = app.api_get("/transactions", &token).await;
    let row = find(&listed["items"], "id", &id(&first));
    assert_eq!(row["category_name"], "Dining");
    assert_eq!(row["needs_category"], false);

    // Without a target its transactions are left without a category.
    let path = format!("/categories/{treats}");
    app.api_ok(delete.clone(), &path, &token, None).await;
    let listed = app.api_get("/transactions", &token).await;
    let row = find(&listed["items"], "id", &id(&second));
    assert_eq!(row["category_name"], Value::Null);
    assert_eq!(row["needs_category"], true);

    // A group goes with its categories; the income group stays.
    let other = group(&app, &token, "Home").await;
    let repairs = category(&app, &token, &other, "Repairs").await;
    let inside = format!("/category-groups/{food}?move_to={dining}");
    app.api_refused(delete.clone(), &inside, &token, None, BAD)
        .await;
    let income = format!("/category-groups/{}", id(&view["income"]));
    app.api_refused(delete.clone(), &income, &token, None, BAD)
        .await;
    let out = format!("/category-groups/{food}?move_to={repairs}");
    app.api_ok(delete.clone(), &out, &token, None).await;
    let groups = app.api_get("/category-groups", &token).await;
    assert!(
        groups
            .as_array()
            .unwrap()
            .iter()
            .all(|group| group["id"] != food.as_str())
    );
    let listed = app.api_get("/transactions", &token).await;
    assert_eq!(
        find(&listed["items"], "id", &id(&first))["category_name"],
        "Repairs"
    );
    app.api_refused(delete, "/category-groups/no-such", &token, None, MISSING)
        .await;
}

#[tokio::test]
async fn an_account_is_edited_closed_into_another_and_reopened() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", 0).await;
    let savings = account(&app, &token, "Savings", 2500).await;
    let empty = account(&app, &token, "Unused", 0).await;
    let path = format!("/accounts/{savings}");
    let patch = Method::PATCH;
    let post = Method::POST;

    let edit = json!({"name": " Rainy day ", "kind": "savings", "on_budget": false});
    assert!(
        app.api_ok(patch.clone(), &path, &token, Some(edit))
            .await
            .is_null()
    );
    let listed = app.api_get("/accounts", &token).await;
    let row = find(&listed, "id", &savings);
    assert_eq!(
        (&row["name"], &row["kind"]),
        (&json!("Rainy day"), &json!("savings"))
    );
    assert_eq!(row["on_budget"], false);
    // A field left out stays as it is.
    let back = Some(json!({"on_budget": true}));
    app.api_ok(patch.clone(), &path, &token, back).await;
    let listed = app.api_get("/accounts", &token).await;
    let row = find(&listed, "id", &savings);
    assert_eq!(
        (&row["name"], &row["kind"]),
        (&json!("Rainy day"), &json!("savings"))
    );
    assert_eq!(row["on_budget"], true);
    let taken = Some(json!({"name": "checking"}));
    let clash = app.api_refused(patch.clone(), &path, &token, taken, CONFLICT);
    assert_eq!(clash.await, "conflict");
    for data in [
        json!({"name": ""}),
        json!({"kind": "bunker"}),
        json!({"closed": true}),
    ] {
        app.api_refused(patch.clone(), &path, &token, Some(data), BAD)
            .await;
    }
    let renamed = Some(json!({"name": "Nowhere"}));
    app.api_refused(patch, "/accounts/no-such", &token, renamed, MISSING)
        .await;

    let close = format!("{path}/close");
    let alone = Some(json!({"transfer_account_id": null}));
    let held = app.api_refused(post.clone(), &close, &token, alone, CONFLICT);
    assert_eq!(held.await, "conflict");
    let itself = Some(json!({"transfer_account_id": savings}));
    app.api_refused(post.clone(), &close, &token, itself, BAD)
        .await;
    let nowhere = Some(json!({"transfer_account_id": "no-such"}));
    app.api_refused(post.clone(), &close, &token, nowhere, MISSING)
        .await;
    let into = Some(json!({"transfer_account_id": checking}));
    assert!(
        app.api_ok(post.clone(), &close, &token, into.clone())
            .await
            .is_null()
    );
    // Closed accounts stay in the list, marked.
    let listed = app.api_get("/accounts", &token).await;
    let row = find(&listed, "id", &savings);
    assert_eq!((&row["closed"], &row["balance"]), (&json!(true), &json!(0)));
    assert_eq!(find(&listed, "id", &checking)["balance"], 2500);
    let moved = app
        .api_get(&format!("/transactions?account_id={checking}"), &token)
        .await;
    assert_eq!(moved["items"][0]["payee_name"], "Transfer from Rainy day");
    assert_eq!(moved["items"][0]["date"], today());

    // A balance cannot go to a closed account, and one never used is deleted, as in Actual.
    let other = format!("/accounts/{checking}/close");
    app.api_refused(
        post.clone(),
        &other,
        &token,
        Some(json!({"transfer_account_id": savings})),
        BAD,
    )
    .await;
    let unused = format!("/accounts/{empty}/close");
    let none = Some(json!({"transfer_account_id": null}));
    app.api_ok(post.clone(), &unused, &token, none).await;
    let listed = app.api_get("/accounts", &token).await;
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["id"] != empty.as_str())
    );

    let reopen = format!("{path}/reopen");
    assert!(
        app.api_ok(post.clone(), &reopen, &token, None)
            .await
            .is_null()
    );
    let listed = app.api_get("/accounts", &token).await;
    assert_eq!(find(&listed, "id", &savings)["closed"], false);
    app.api_refused(post, "/accounts/no-such/reopen", &token, None, MISSING)
        .await;
    // What an Actual client downloads has the same account, open and on budget.
    let file = Downloaded::open(&app.download(&token, HOME).await.body).await;
    let stored = account::Entity::find_by_id(savings.as_str())
        .one(&file.db)
        .await;
    let stored = stored.unwrap().unwrap();
    assert_eq!((stored.closed, stored.offbudget), (Some(0), Some(0)));
    assert_eq!(stored.name.as_deref(), Some("Rainy day"));
}

#[tokio::test]
async fn merged_payees_become_the_one_named_and_keep_their_transactions() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", 0).await;
    let savings = account(&app, &token, "Savings", 0).await;
    let food = group(&app, &token, "Food").await;
    let dining = category(&app, &token, &food, "Dining").await;
    let kept = spend(&app, &token, &checking, "Lantern Cafe", &dining, -100).await;
    let second = spend(&app, &token, &checking, "LANTERN CAFE #12", &dining, -200).await;
    let third = spend(&app, &token, &checking, "Lantern", &dining, -300).await;
    let payee = |row: &Value| row["payee_id"].as_str().unwrap().to_owned();
    let (target, a, b) = (payee(&kept), payee(&second), payee(&third));

    let path = format!("/payees/{target}/merge");
    let post = Method::POST;
    for ids in [
        json!([]),
        json!([target]),
        json!([a, a]),
        json!([a, "no-such"]),
        json!([""]),
    ] {
        let data = Some(json!({ "payee_ids": ids }));
        app.api_refused(post.clone(), &path, &token, data, BAD)
            .await;
    }
    let both = Some(json!({"payee_ids": [a, b]}));
    app.api_refused(
        post.clone(),
        "/payees/no-such/merge",
        &token,
        both.clone(),
        MISSING,
    )
    .await;
    // A payee that stands for an account is not among them.
    let mut transfer = json!({
        "date": today(), "account_id": checking, "payee_name": "", "category_id": null,
        "amount": -50, "notes": "", "cleared": false, "splits": [],
    });
    transfer["transfer_account_id"] = json!(savings);
    app.api_made("/transactions", &token, transfer).await;
    assert_eq!(
        app.api_get("/payees", &token)
            .await
            .as_array()
            .unwrap()
            .len(),
        3
    );

    assert!(
        app.api_ok(post.clone(), &path, &token, both.clone())
            .await
            .is_null()
    );
    let payees = app.api_get("/payees", &token).await;
    assert_eq!(payees.as_array().unwrap().len(), 1);
    assert_eq!(payees[0]["id"], target.as_str());
    assert_eq!(payees[0]["name"], "Lantern Cafe");
    assert_eq!(payees[0]["transaction_count"], 3);
    let listed = app
        .api_get(&format!("/transactions?category_id={dining}"), &token)
        .await;
    let rows = listed["items"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row["payee_name"] == "Lantern Cafe"));
    // They are gone: merging them again names payees that do not exist.
    app.api_refused(post, &path, &token, both, BAD).await;
}
