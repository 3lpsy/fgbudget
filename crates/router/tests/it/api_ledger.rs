//! The ledger side of fgbudget's own API through the real router: accounts, transactions,
//! payees and rules, and that what it writes is what an Actual client then syncs.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, find, household, keys};
use crate::support::budget::{Downloaded, NODE_A, rule_messages, sync_request};
use axum::http::{Method, StatusCode};
use chrono::{Days, Utc};
use fgbudget_actual_orm::{rule, transaction};
use fgbudget_sync_proto::{Message, decode};
use sea_orm::EntityTrait;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const MISSING: StatusCode = StatusCode::NOT_FOUND;
const CONFLICT: StatusCode = StatusCode::CONFLICT;

fn today() -> String {
    Utc::now().date_naive().format("%Y-%m-%d").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn account(app: &TestApp, token: &str, name: &str, on_budget: bool, balance: i64) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": on_budget, "starting_balance": balance,
    });
    id(&app.api_made("/accounts", token, data).await)
}

async fn category(app: &TestApp, token: &str, name: &str) -> String {
    let group = app
        .api_made(
            "/category-groups",
            token,
            json!({"name": format!("{name} group")}),
        )
        .await;
    let data = json!({"group_id": group["id"], "name": name});
    id(&app.api_made("/categories", token, data).await)
}

/// A transaction as the UI enters one, with the fields a test changes.
fn entry(account: &str, payee: &str, category: Option<&str>, amount: i64) -> Value {
    json!({
        "date": today(), "account_id": account, "payee_name": payee, "category_id": category,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    })
}

async fn listed(app: &TestApp, token: &str, query: &str) -> Vec<Value> {
    let page = app.api_get(&format!("/transactions?{query}"), token).await;
    assert_eq!(keys(&page), ["items", "next"]);
    page["items"].as_array().unwrap().clone()
}

#[tokio::test]
async fn accounts_are_opened_listed_and_reconciled() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let off = account(&app, &token, "Brokerage", false, 0).await;
    let data =
        json!({"name": " Wallet ", "kind": "cash", "on_budget": true, "starting_balance": 4000});
    let made = app.api_made("/accounts", &token, data).await;
    let shape = [
        "balance",
        "cleared_balance",
        "closed",
        "id",
        "kind",
        "last_reconciled",
        "name",
        "on_budget",
        "pending_count",
        "sync",
        "uncleared_count",
        "updated",
    ];
    assert_eq!(keys(&made), shape);
    assert_eq!(
        keys(&made["sync"]),
        [
            "bank_balance",
            "bank_balance_at",
            "connection_id",
            "difference",
            "institution",
            "last_sync_at",
            "message",
            "state"
        ]
    );
    let wallet = id(&made);

    let accounts = app.api_get("/accounts", &token).await;
    // On budget first, whatever was opened first.
    let order: Vec<String> = accounts.as_array().unwrap().iter().map(id).collect();
    assert_eq!(order, [wallet.clone(), off.clone()]);
    let listed = find(&accounts, "id", &wallet);
    assert_eq!(listed, &made);
    let expected = json!({
        "id": wallet, "name": "Wallet", "kind": "cash", "on_budget": true, "closed": false,
        "balance": 4000, "cleared_balance": 4000, "uncleared_count": 0, "pending_count": 0,
        "last_reconciled": null, "updated": today(),
        "sync": {"state": "manual", "connection_id": null, "last_sync_at": null, "message": null,
                 "bank_balance": null, "bank_balance_at": null, "difference": null,
                 "institution": null},
    });
    assert_eq!(listed, &expected);
    let brokerage = find(&accounts, "id", &off);
    assert_eq!(brokerage["kind"], "checking");
    assert_eq!(brokerage["updated"], Value::Null);

    let post = Method::POST;
    let path = format!("/accounts/{wallet}/reconciliations");
    let statement = Some(json!({"statement_balance": 4500}));
    let done = app
        .api_ok(post.clone(), &path, &token, statement.clone())
        .await;
    assert_eq!(done, json!({"reconciled_count": 1, "adjustment": 500}));
    let again = app
        .api_ok(post.clone(), &path, &token, statement.clone())
        .await;
    assert_eq!(again, json!({"reconciled_count": 0, "adjustment": 0}));
    let accounts = app.api_get("/accounts", &token).await;
    let listed = find(&accounts, "id", &wallet);
    assert_eq!(listed["balance"], 4500);
    assert_eq!(listed["last_reconciled"], today());

    app.api_refused(
        post.clone(),
        "/accounts/no-such/reconciliations",
        &token,
        statement,
        MISSING,
    )
    .await;
    let blank = json!({"name": "", "kind": "cash", "on_budget": true, "starting_balance": 0});
    app.api_refused(post.clone(), "/accounts", &token, Some(blank), BAD)
        .await;
    let odd = json!({"name": "Vault", "kind": "bunker", "on_budget": true, "starting_balance": 0});
    app.api_refused(post, "/accounts", &token, Some(odd), BAD)
        .await;
}

#[tokio::test]
async fn a_transaction_is_entered_listed_replaced_and_deleted() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true, 0).await;
    let dining = category(&app, &token, "Dining").await;
    let made = app
        .api_made(
            "/transactions",
            &token,
            entry(&checking, "Lantern Cafe", Some(&dining), -1250),
        )
        .await;
    let shape = [
        "account_id",
        "account_name",
        "amount",
        "categorized_at",
        "category_id",
        "category_name",
        "cleared",
        "date",
        "id",
        "imported",
        "needs_category",
        "notes",
        "payee_id",
        "payee_name",
        "pending",
        "reconciled",
        "splits",
        "transfer_account_id",
        "transfer_account_name",
    ];
    assert_eq!(keys(&made), shape);
    let assigned = made["categorized_at"].as_str().unwrap();
    assert!(chrono::DateTime::parse_from_rfc3339(assigned).is_ok());
    let payee = made["payee_id"].as_str().unwrap().to_owned();
    let expected = json!({
        "id": made["id"], "date": today(), "account_id": checking, "account_name": "Checking",
        "payee_id": payee, "payee_name": "Lantern Cafe", "category_id": dining,
        "category_name": "Dining", "categorized_at": assigned, "amount": -1250, "notes": "", "cleared": false,
        "reconciled": false, "imported": false, "pending": false,
        "transfer_account_id": null,
        "transfer_account_name": null, "splits": [], "needs_category": false,
    });
    assert_eq!(made, expected);

    // The same name, case aside, is the same payee; no category on budget needs one.
    let second = app
        .api_made(
            "/transactions",
            &token,
            entry(&checking, "lantern cafe", None, -300),
        )
        .await;
    assert_eq!(second["payee_id"], payee.as_str());
    assert_eq!(second["needs_category"], true);
    let payees = app.api_get("/payees", &token).await;
    let cafe = find(&payees, "id", &payee);
    assert_eq!(cafe["transaction_count"], 2);
    assert_eq!(cafe["last_used"], today());

    assert_eq!(listed(&app, &token, "").await.len(), 2);
    let found = listed(&app, &token, "uncategorized=true").await;
    assert_eq!(found.iter().map(id).collect::<Vec<_>>(), [id(&second)]);
    let found = listed(&app, &token, &format!("category_id={dining}")).await;
    assert_eq!(found, std::slice::from_ref(&made));
    assert_eq!(listed(&app, &token, "search=LANTERN").await.len(), 2);
    let found = listed(&app, &token, "search=12.50").await;
    assert_eq!(found.iter().map(id).collect::<Vec<_>>(), [id(&made)]);
    assert_eq!(
        listed(&app, &token, "search=nothing-like-it").await.len(),
        0
    );
    assert_eq!(listed(&app, &token, "uncleared=true").await.len(), 2);
    let range = format!("from={0}&to={0}&account_id={checking}", today());
    assert_eq!(listed(&app, &token, &range).await.len(), 2);
    assert_eq!(listed(&app, &token, "to=1999-12-31").await.len(), 0);

    let path = format!("/transactions/{}", id(&made));
    let mut replaced = entry(&checking, "", None, -1400);
    replaced["notes"] = json!("two coffees");
    replaced["cleared"] = json!(true);
    let after = app.api_ok(Method::PUT, &path, &token, Some(replaced)).await;
    assert_eq!(after["id"], made["id"]);
    assert_eq!(after["amount"], -1400);
    assert_eq!(after["payee_id"], Value::Null);
    assert_eq!(after["payee_name"], "");
    assert_eq!(after["category_id"], Value::Null);
    assert_eq!(after["notes"], "two coffees");
    assert_eq!(after["cleared"], true);
    assert_eq!(after["needs_category"], true);
    assert_eq!(listed(&app, &token, "uncleared=true").await.len(), 1);

    assert!(
        app.api_ok(Method::DELETE, &path, &token, None)
            .await
            .is_null()
    );
    assert_eq!(listed(&app, &token, "").await.len(), 1);
    app.api_refused(Method::DELETE, &path, &token, None, MISSING)
        .await;
    let gone = Some(entry(&checking, "", None, -1));
    app.api_refused(Method::PUT, &path, &token, gone, MISSING)
        .await;
}

#[tokio::test]
async fn transaction_search_ignores_case_and_accents_in_every_text_it_reads() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true, 0).await;
    let grocery = category(&app, &token, "Épicerie").await;
    let school = app
        .api_made(
            "/transactions",
            &token,
            entry(&checking, "École Lumière", None, -2500),
        )
        .await;
    let mut dessert = entry(&checking, "Harbor Bakery", Some(&grocery), -700);
    dessert["notes"] = json!("Crème brûlée");
    let dessert = app.api_made("/transactions", &token, dessert).await;

    // As an Actual client finds them: any case, with or without the accents.
    for (search, wanted) in [
        ("ecole", &school),
        ("%C3%89COLE", &school),
        ("lumi%C3%A8re", &school),
        ("BRULEE", &dessert),
        ("cr%C3%A8me%20br%C3%BBl%C3%A9e", &dessert),
        ("epicerie", &dessert),
    ] {
        let found = listed(&app, &token, &format!("search={search}")).await;
        assert_eq!(
            found.iter().map(id).collect::<Vec<_>>(),
            [id(wanted)],
            "{search}"
        );
    }
    assert!(listed(&app, &token, "search=%C3%A9colier").await.is_empty());
}

#[tokio::test]
async fn a_transaction_that_cannot_be_is_refused_before_anything_is_written() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true, 0).await;
    let dining = category(&app, &token, "Dining").await;
    let post = Method::POST;
    let mut bad_date = entry(&checking, "Lantern Cafe", None, -5);
    bad_date["date"] = json!("16/11/2026");
    let mut extra = entry(&checking, "Lantern Cafe", None, -5);
    extra["color"] = json!("red");
    let mut one_part = entry(&checking, "Lantern Cafe", None, -5);
    one_part["splits"] = json!([{"category_id": dining, "amount": -5, "notes": ""}]);
    let mut uneven = entry(&checking, "Lantern Cafe", None, -5);
    uneven["splits"] = json!([
        {"category_id": dining, "amount": -2, "notes": ""},
        {"category_id": null, "amount": -2, "notes": ""},
    ]);
    let mut both = uneven.clone();
    both["splits"][1]["amount"] = json!(-3);
    both["category_id"] = json!(dining);
    let mut to_itself = entry(&checking, "", None, -5);
    to_itself["transfer_account_id"] = json!(checking);
    for (case, data) in [bad_date, extra, one_part, uneven, both, to_itself]
        .into_iter()
        .enumerate()
    {
        let reply = app.api(post.clone(), "/transactions", Some(&token), Some(data));
        assert_eq!(reply.await.status, BAD, "case {case}");
    }
    let nowhere = entry("no-such-account", "Lantern Cafe", None, -5);
    app.api_refused(
        post.clone(),
        "/transactions",
        &token,
        Some(nowhere),
        MISSING,
    )
    .await;
    let uncategory = entry(&checking, "Lantern Cafe", Some("no-such-category"), -5);
    app.api_refused(post, "/transactions", &token, Some(uncategory), MISSING)
        .await;
    // None of the refusals left a transaction or a payee behind.
    assert_eq!(listed(&app, &token, "").await.len(), 0);
    assert_eq!(app.api_get("/payees", &token).await, json!([]));
}

#[tokio::test]
async fn a_split_keeps_its_parts_and_a_transfer_writes_both_sides() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true, 0).await;
    let savings = account(&app, &token, "Savings", true, 0).await;
    let dining = category(&app, &token, "Dining").await;
    let household_goods = category(&app, &token, "Household").await;

    let mut split = entry(&checking, "Fernhill Market", None, -9000);
    split["splits"] = json!([
        {"category_id": dining, "amount": -6000, "notes": "party"},
        {"category_id": household_goods, "amount": -3000},
    ]);
    let made = app.api_made("/transactions", &token, split.clone()).await;
    let expected = json!([
        {"category_id": dining, "category_name": "Dining", "amount": -6000, "notes": "party"},
        {"category_id": household_goods, "category_name": "Household", "amount": -3000, "notes": ""},
    ]);
    assert_eq!(made["splits"], expected);
    assert_eq!(made["category_id"], Value::Null);
    assert_eq!(made["needs_category"], false);
    // A part's category finds the whole split.
    let found = listed(&app, &token, &format!("category_id={household_goods}")).await;
    assert_eq!(found, std::slice::from_ref(&made));

    let path = format!("/transactions/{}", id(&made));
    split["splits"][0]["amount"] = json!(-5000);
    split["splits"][1] = json!({"category_id": null, "amount": -4000, "notes": ""});
    let moved = app
        .api_ok(Method::PUT, &path, &token, Some(split.clone()))
        .await;
    assert_eq!(moved["splits"][0]["amount"], -5000);
    assert_eq!(moved["splits"][1]["category_id"], Value::Null);
    assert_eq!(moved["needs_category"], true);
    split["amount"] = json!(-10_000);
    split["splits"][0]["amount"] = json!(-6000);
    let bigger = app.api_ok(Method::PUT, &path, &token, Some(split)).await;
    assert_eq!(bigger["amount"], -10_000);
    assert_eq!(bigger["splits"].as_array().unwrap().len(), 2);
    let plain = entry(&checking, "Fernhill Market", Some(&dining), -10_000);
    let plain = app.api_ok(Method::PUT, &path, &token, Some(plain)).await;
    assert_eq!(plain["splits"], json!([]));
    assert_eq!(plain["category_name"], "Dining");
    assert_eq!(listed(&app, &token, "").await.len(), 1);

    let mut transfer = entry(&checking, "", None, -2500);
    transfer["transfer_account_id"] = json!(savings);
    let sent = app.api_made("/transactions", &token, transfer).await;
    assert_eq!(sent["transfer_account_id"], savings.as_str());
    assert_eq!(sent["transfer_account_name"], "Savings");
    assert_eq!(sent["payee_name"], "Transfer to Savings");
    assert_eq!(sent["payee_id"], Value::Null);
    assert_eq!(sent["needs_category"], false);
    let other = listed(&app, &token, &format!("account_id={savings}")).await;
    assert_eq!(other.len(), 1);
    assert_eq!(other[0]["amount"], 2500);
    assert_eq!(other[0]["payee_name"], "Transfer from Checking");
    assert_eq!(other[0]["transfer_account_id"], checking.as_str());
    // Transfer payees stand for accounts: the payee list is people and shops.
    let payees = app.api_get("/payees", &token).await;
    let names: Vec<&str> = payees
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Fernhill Market"]);

    let path = format!("/transactions/{}", id(&sent));
    app.api_ok(Method::DELETE, &path, &token, None).await;
    assert_eq!(
        listed(&app, &token, &format!("account_id={savings}"))
            .await
            .len(),
        0
    );
}

#[tokio::test]
async fn the_list_pages_by_cursor_and_a_reconciled_transaction_is_locked() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking", true, 0).await;
    let mut made = Vec::new();
    // A day apart, so the order is the dates' and not the clock's.
    for (days_ago, amount) in [(2, -100), (1, -200), (0, -300)] {
        let day = Utc::now().date_naive() - Days::new(days_ago);
        let mut data = entry(&checking, "Lantern Cafe", None, amount);
        data["date"] = json!(day.format("%Y-%m-%d").to_string());
        data["cleared"] = json!(true);
        made.push(id(&app.api_made("/transactions", &token, data).await));
    }
    let first = app.api_get("/transactions?size=2", &token).await;
    assert_eq!(first["items"].as_array().unwrap().len(), 2);
    let next = first["next"].as_str().unwrap();
    let after: String = url::form_urlencoded::byte_serialize(next.as_bytes()).collect();
    let second = app
        .api_get(&format!("/transactions?size=2&after={after}"), &token)
        .await;
    assert_eq!(second["items"].as_array().unwrap().len(), 1);
    assert!(second["next"].is_null());
    let mut seen: Vec<String> = first["items"].as_array().unwrap().iter().map(id).collect();
    seen.push(id(&second["items"][0]));
    // Newest entry first: the reverse of how they were made.
    made.reverse();
    assert_eq!(seen, made);
    let get = Method::GET;
    for query in [
        "size=0",
        "size=501",
        "after=not-a-cursor",
        "page=2",
        "from=yesterday",
    ] {
        let path = format!("/transactions?{query}");
        app.api_refused(get.clone(), &path, &token, None, BAD).await;
    }

    let path = format!("/accounts/{checking}/reconciliations");
    let statement = Some(json!({"statement_balance": -600}));
    let done = app.api_ok(Method::POST, &path, &token, statement).await;
    assert_eq!(done, json!({"reconciled_count": 3, "adjustment": 0}));
    let path = format!("/transactions/{}", made[0]);
    let edit = Some(entry(&checking, "Lantern Cafe", None, -1));
    let locked = app.api_refused(Method::PUT, &path, &token, edit, CONFLICT);
    assert_eq!(locked.await, "conflict");
    app.api_refused(Method::DELETE, &path, &token, None, CONFLICT)
        .await;
    assert!(
        listed(&app, &token, "")
            .await
            .iter()
            .all(|row| row["reconciled"] == true)
    );
}

#[tokio::test]
async fn payees_are_made_renamed_and_deleted() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let made = app
        .api_made("/payees", &token, json!({"name": "Lantern Cafe"}))
        .await;
    let shape = [
        "id",
        "last_used",
        "name",
        "rule_category_name",
        "transaction_count",
    ];
    assert_eq!(keys(&made), shape);
    let cafe = id(&made);
    let expected = json!({
        "id": cafe, "name": "Lantern Cafe", "transaction_count": 0, "last_used": null,
        "rule_category_name": null,
    });
    assert_eq!(made, expected);
    let market = id(&app
        .api_made("/payees", &token, json!({"name": "Fernhill Market"}))
        .await);

    let post = Method::POST;
    let put = Method::PUT;
    let same = Some(json!({"name": "LANTERN CAFE"}));
    let clash = app.api_refused(post.clone(), "/payees", &token, same.clone(), CONFLICT);
    assert_eq!(clash.await, "conflict");
    app.api_refused(post, "/payees", &token, Some(json!({"name": " "})), BAD)
        .await;
    let path = format!("/payees/{market}");
    app.api_refused(put.clone(), &path, &token, same, CONFLICT)
        .await;
    let renamed = Some(json!({"name": "Fernhill Co-op"}));
    assert!(
        app.api_ok(put.clone(), &path, &token, renamed)
            .await
            .is_null()
    );
    // Its own name, in another case, is no clash.
    let recased = Some(json!({"name": "fernhill co-op"}));
    app.api_ok(put.clone(), &path, &token, recased).await;
    let nobody = Some(json!({"name": "Nobody Known"}));
    app.api_refused(put, "/payees/no-such", &token, nobody, MISSING)
        .await;

    // By name, case aside.
    let payees = app.api_get("/payees", &token).await;
    let names: Vec<&str> = payees
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["fernhill co-op", "Lantern Cafe"]);

    let path = format!("/payees/{cafe}");
    assert!(
        app.api_ok(Method::DELETE, &path, &token, None)
            .await
            .is_null()
    );
    app.api_refused(Method::DELETE, &path, &token, None, MISSING)
        .await;
    assert_eq!(
        app.api_get("/payees", &token)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn rules_are_written_as_actual_stores_them_and_read_back_in_words() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let dining = category(&app, &token, "Dining").await;
    let cafe = id(&app
        .api_made("/payees", &token, json!({"name": "Lantern Cafe"}))
        .await);
    let data = json!({
        "match": "any",
        "conditions": [
            {"field": "payee", "op": "is", "value": cafe},
            {"field": "amount", "op": "less_than", "value": "-500"},
            {"field": "notes", "op": "contains", "value": "coffee"},
        ],
        "actions": [
            {"field": "category", "value": dining},
            {"field": "cleared", "value": "true"},
        ],
    });
    let made = app.api_made("/rules", &token, data.clone()).await;
    let shape = [
        "actions",
        "conditions",
        "editable",
        "id",
        "match",
        "outcome",
        "summary",
    ];
    assert_eq!(keys(&made), shape);
    assert_eq!(made["match"], "any");
    assert_eq!(made["conditions"], data["conditions"]);
    assert_eq!(made["actions"], data["actions"]);
    assert_eq!(made["editable"], true);
    let summary = "Payee is Lantern Cafe or Amount is less than -5.00 or Notes contains \u{201c}coffee\u{201d}";
    assert_eq!(made["summary"], summary);
    assert_eq!(made["outcome"], "Set category Dining, Mark cleared");
    let rule_id = id(&made);
    assert_eq!(app.api_get("/rules", &token).await, json!([made]));

    // Stored under the column names and operators an Actual client reads.
    let zip = app.download(&token, HOME).await.body;
    let file = Downloaded::open(&zip).await;
    let stored = rule::Entity::find_by_id(rule_id.as_str())
        .one(&file.db)
        .await;
    let stored = stored.unwrap().unwrap();
    assert_eq!(stored.conditions_op.as_deref(), Some("or"));
    let conditions: Value = serde_json::from_str(stored.conditions.as_deref().unwrap()).unwrap();
    let expected = json!([
        {"op": "is", "field": "description", "value": cafe, "type": "id"},
        {"op": "lt", "field": "amount", "value": -500, "type": "number"},
        {"op": "contains", "field": "notes", "value": "coffee", "type": "string"},
    ]);
    assert_eq!(conditions, expected);
    let actions: Value = serde_json::from_str(stored.actions.as_deref().unwrap()).unwrap();
    let expected = json!([
        {"op": "set", "field": "category", "value": dining, "type": "id"},
        {"op": "set", "field": "cleared", "value": true, "type": "boolean"},
    ]);
    assert_eq!(actions, expected);

    // One "payee is" condition and a category: the payee list names the category.
    let path = format!("/rules/{rule_id}");
    let simple = json!({
        "match": "all",
        "conditions": [{"field": "payee", "op": "is", "value": cafe}],
        "actions": [{"field": "category", "value": dining}],
    });
    let done = app
        .api_ok(Method::PUT, &path, &token, Some(simple.clone()))
        .await;
    assert!(done.is_null());
    let rules = app.api_get("/rules", &token).await;
    assert_eq!(rules[0]["summary"], "Payee is Lantern Cafe");
    assert_eq!(rules[0]["match"], "all");
    let payees = app.api_get("/payees", &token).await;
    assert_eq!(find(&payees, "id", &cafe)["rule_category_name"], "Dining");

    let post = Method::POST;
    let mut empty = simple.clone();
    empty["conditions"] = json!([]);
    let mut blank = simple.clone();
    blank["actions"][0]["value"] = json!("  ");
    let mut odd_op = simple.clone();
    odd_op["conditions"][0] = json!({"field":"account","op":"starts_with","value":"checking"});
    let mut words = simple.clone();
    words["conditions"][0] = json!({"field": "amount", "op": "is", "value": "five"});
    for (case, data) in [empty, blank, odd_op, words].into_iter().enumerate() {
        let reply = app.api(post.clone(), "/rules", Some(&token), Some(data));
        assert_eq!(reply.await.status, BAD, "case {case}");
    }
    let mut stranger = simple.clone();
    stranger["conditions"][0]["value"] = json!("no-such-payee");
    app.api_refused(post, "/rules", &token, Some(stranger), MISSING)
        .await;
    app.api_refused(Method::PUT, "/rules/no-such", &token, Some(simple), MISSING)
        .await;
    assert!(
        app.api_ok(Method::DELETE, &path, &token, None)
            .await
            .is_null()
    );
    app.api_refused(Method::DELETE, &path, &token, None, MISSING)
        .await;
    assert_eq!(app.api_get("/rules", &token).await, json!([]));
}

#[tokio::test]
async fn a_rule_from_an_actual_client_keeps_what_this_api_cannot_say() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let conditions = json!([
        {"op": "contains", "field": "notes", "value": "coffee", "type": "string", "futureKey": 7},
    ]);
    let actions = json!([
        {"op": "set", "field": "notes", "value": "cafe", "type": "string", "options": {"splitIndex": 0}},
    ]);
    let mut messages = rule_messages(1, "rule-kept", &conditions, &actions);
    let matches = json!([{"op": "matches", "field": "notes", "value": "^c", "type": "string"}]);
    messages.extend(rule_messages(10, "rule-other", &matches, &actions));
    app.synced(&token, &sync_request(HOME, &group, messages))
        .await;

    let rules = app.api_get("/rules", &token).await;
    let kept = find(&rules, "id", "rule-kept");
    assert_eq!(kept["editable"], true);
    assert_eq!(kept["summary"], "Notes contains \u{201c}coffee\u{201d}");
    assert_eq!(kept["outcome"], "Set notes \u{201c}cafe\u{201d}");
    let other = find(&rules, "id", "rule-other");
    assert_eq!(other["editable"], false);
    assert_eq!(other["conditions"], json!([]));
    assert_eq!(other["summary"], "(a condition set in Actual)");

    // Changing a value preserves client metadata on both the untouched condition and the edited action.
    let data = json!({
        "match": "all",
        "conditions": [{"field": "notes", "op": "contains", "value": "coffee"}],
        "actions": [{"field": "notes", "value": "coffee shop"}],
    });
    app.api_ok(Method::PUT, "/rules/rule-kept", &token, Some(data.clone()))
        .await;
    let locked = app.api_refused(
        Method::PUT,
        "/rules/rule-other",
        &token,
        Some(data),
        CONFLICT,
    );
    assert_eq!(locked.await, "conflict");
    let file = Downloaded::open(&app.download(&token, HOME).await.body).await;
    let stored = rule::Entity::find_by_id("rule-kept").one(&file.db).await;
    let stored = stored.unwrap().unwrap();
    let kept: Value = serde_json::from_str(stored.conditions.as_deref().unwrap()).unwrap();
    assert_eq!(kept, conditions);
    let replaced: Value = serde_json::from_str(stored.actions.as_deref().unwrap()).unwrap();
    let mut expected = actions;
    expected[0]["value"] = json!("coffee shop");
    assert_eq!(replaced, expected);
}

#[tokio::test]
async fn what_the_api_writes_reaches_a_fresh_client_and_the_next_download() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (zip, group) = app.uploaded(&token, HOME).await;
    let wallet = account(&app, &token, "Wallet", true, 0).await;
    let made = app
        .api_made(
            "/transactions",
            &token,
            entry(&wallet, "Lantern Cafe", None, -1250),
        )
        .await;
    let transaction_id = id(&made);

    // A client that has synced nothing asks for everything since before the upload.
    let answer = app
        .synced(&token, &sync_request(HOME, &group, Vec::new()))
        .await;
    let received: Vec<Message> = answer
        .messages
        .iter()
        .map(|message| decode(&message.content).unwrap())
        .collect();
    let value_of = |dataset: &str, row: &str, column: &str| {
        let found = received
            .iter()
            .find(|m| m.dataset == dataset && m.row == row && m.column == column);
        found.map(|message| message.value.clone())
    };
    assert_eq!(
        value_of("accounts", &wallet, "name").as_deref(),
        Some("S:Wallet")
    );
    assert_eq!(
        value_of("transactions", &transaction_id, "amount").as_deref(),
        Some("N:-1250")
    );
    assert_eq!(
        value_of("transactions", &transaction_id, "acct"),
        Some(format!("S:{wallet}"))
    );
    let payee = made["payee_id"].as_str().unwrap();
    assert_eq!(
        value_of("payees", payee, "name").as_deref(),
        Some("S:Lantern Cafe")
    );
    // Every message is the server's own, stamped by one node that is not a client's.
    let node = &answer.messages[0].timestamp[30..];
    assert!(node != NODE_A && node.len() == 16, "{node}");
    assert!(answer.messages.iter().all(|m| &m.timestamp[30..] == node));

    let download = app.download(&token, HOME).await;
    assert!(download.body != zip);
    let file = Downloaded::open(&download.body).await;
    assert_eq!(file.account_name(&wallet).await.as_deref(), Some("Wallet"));
    let row = transaction::Entity::find_by_id(transaction_id.as_str())
        .one(&file.db)
        .await;
    let row = row.unwrap().unwrap();
    assert_eq!(row.amount, Some(-1250));
    assert_eq!(row.acct.as_deref(), Some(wallet.as_str()));
    assert_eq!(row.description.as_deref(), Some(payee));
    assert_ne!(row.tombstone, Some(1));
    assert_eq!(file.logged().await, answer.messages.len() as u64);
}

#[tokio::test]
async fn transfer_confirmation_requires_the_on_budget_category_and_exposes_the_peer_in_its_own_register()
 {
    let app = TestApp::new().await;
    let owner = household(&app).await;
    let checking = account(&app, &owner, "Checking", true, 0).await;
    let tracking = account(&app, &owner, "Tracking", false, 0).await;
    let cat = category(&app, &owner, "Repayment").await;
    let made = app
        .api_made(
            "/transactions",
            &owner,
            entry(&tracking, "Payment", None, 1500),
        )
        .await;
    let path = format!(
        "/transactions/{}/confirm-transfer",
        made["id"].as_str().unwrap()
    );
    let absent = app
        .api(
            Method::POST,
            &path,
            Some(&owner),
            Some(json!({"account_id":checking})),
        )
        .await;
    assert_eq!(absent.status, BAD);
    let result = app
        .api_ok(
            Method::POST,
            &path,
            &owner,
            Some(json!({"account_id":checking,"category_id":cat})),
        )
        .await;
    let peer = result["transfer_transaction_id"].as_str().unwrap();
    let fetched = app.api_get(&format!("/transactions/{peer}"), &owner).await;
    assert_eq!(fetched["category_id"], cat);
    assert_eq!(fetched["amount"], -1500);
    assert_eq!(fetched["cleared"], false);
    assert_eq!(fetched["transfer_transaction_id"], made["id"]);
    assert!(result["category_id"].is_null());
}
