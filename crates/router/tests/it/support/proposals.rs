//! Proposals through the real router: a server with them on, a small invented budget to
//! propose changes to, and the requests a person and a client send. Nothing here is real.

use axum::http::{Method, StatusCode};
use chrono::Utc;
use fgbudget_handlers::ProposalSettings;
use serde_json::{Value, json};

use super::TestApp;
use super::api::{household, keys};

pub const PROPOSALS: &str = "/proposals";
/// Shaped like a proposal's id and nobody's.
pub const NO_PROPOSAL: &str = "0c9d2e4f-6a8b-4c1d-9e3f-5a7b9c1d3e5f";

/// The default settings with the feature on.
pub fn on() -> ProposalSettings {
    ProposalSettings {
        enabled: true,
        ..ProposalSettings::default()
    }
}

/// A server with proposals on and ada signed in to her one budget: the server, her token.
pub async fn started() -> (TestApp, String) {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let token = household(&app).await;
    (app, token)
}

pub fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

pub fn today() -> String {
    Utc::now().date_naive().format("%Y-%m-%d").to_string()
}

pub fn this_month() -> String {
    Utc::now().date_naive().format("%Y-%m").to_string()
}

pub async fn account(app: &TestApp, token: &str, name: &str) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

pub async fn group(app: &TestApp, token: &str, name: &str) -> String {
    id(&app
        .api_made("/category-groups", token, json!({ "name": name }))
        .await)
}

pub async fn category(app: &TestApp, token: &str, group: &str, name: &str) -> String {
    let data = json!({"group_id": group, "name": name});
    id(&app.api_made("/categories", token, data).await)
}

/// A transaction a person entered today, uncleared and without a category.
pub fn entry(account: &str, payee: &str, amount: i64) -> Value {
    json!({
        "date": today(), "account_id": account, "payee_name": payee, "category_id": null,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    })
}

pub async fn entered(
    app: &TestApp,
    token: &str,
    account: &str,
    payee: &str,
    amount: i64,
) -> String {
    let data = entry(account, payee, amount);
    id(&app.api_made("/transactions", token, data).await)
}

pub async fn listed(app: &TestApp, token: &str) -> Vec<Value> {
    let page = app.api_get("/transactions?size=500", token).await;
    page["items"].as_array().unwrap().clone()
}

pub async fn row(app: &TestApp, token: &str, wanted: &str) -> Value {
    let rows = listed(app, token).await;
    let found = rows.iter().find(|row| row["id"] == wanted);
    found
        .unwrap_or_else(|| panic!("no transaction {wanted}"))
        .clone()
}

/// A rule that files one payee under one category, as `POST /rules` takes it.
pub fn rule(payee: &str, category: &str) -> Value {
    json!({
        "match": "all",
        "conditions": [{"field": "payee", "op": "is", "value": payee}],
        "actions": [{"field": "category", "value": category}],
    })
}

/// Everything a proposal may change, as the API shows it: equal before and after means the
/// budget did not move.
pub async fn snapshot(app: &TestApp, token: &str) -> Value {
    let transactions = listed(app, token).await;
    let rules = app.api_get("/rules", token).await;
    let groups = app.api_get("/category-groups", token).await;
    let accounts = app.api_get("/accounts", token).await;
    let month = app
        .api_get(&format!("/months/{}", this_month()), token)
        .await;
    json!({
        "transactions": transactions, "rules": rules, "groups": groups, "accounts": accounts,
        "month": month,
    })
}

/// What a person tells two transactions apart by, sorted by id: a merge taken back restores
/// these, whatever else it leaves on the rows.
pub async fn ledger(app: &TestApp, token: &str) -> Vec<Value> {
    let mut rows = listed(app, token).await;
    rows.sort_by_key(id);
    let shown = |row: &Value| {
        json!({
            "id": row["id"], "account_id": row["account_id"], "payee_name": row["payee_name"],
            "amount": row["amount"], "category_id": row["category_id"],
            "transfer_account_id": row["transfer_account_id"],
        })
    };
    rows.iter().map(shown).collect()
}

/// Proposes `action` with this note. It must be stored: the proposal.
pub async fn noted(app: &TestApp, token: &str, action: Value, note: &str) -> Value {
    let data = json!({"action": action, "note": note});
    app.api_made(PROPOSALS, token, data).await
}

pub async fn proposed(app: &TestApp, token: &str, action: Value) -> Value {
    noted(app, token, action, "").await
}

/// A proposal to file these transactions under a category: its id.
pub async fn filing(app: &TestApp, token: &str, rows: &[&str], category: &str) -> String {
    let action = json!({"type": "set_category", "transaction_ids": rows, "category_id": category});
    id(&proposed(app, token, action).await)
}

pub async fn shown(app: &TestApp, token: &str, proposal: &str) -> Value {
    app.api_get(&format!("{PROPOSALS}/{proposal}"), token).await
}

pub fn approve_path(proposal: &str) -> String {
    format!("{PROPOSALS}/{proposal}/approve")
}

pub fn reject_path(proposal: &str) -> String {
    format!("{PROPOSALS}/{proposal}/reject")
}

/// An approval that must apply: the decision.
pub async fn approved(app: &TestApp, token: &str, proposal: &str) -> Value {
    let path = approve_path(proposal);
    app.api_ok(Method::POST, &path, token, None).await
}

/// A rejection that must be taken: the decision.
pub async fn rejected(app: &TestApp, token: &str, proposal: &str) -> Value {
    let path = reject_path(proposal);
    app.api_ok(Method::POST, &path, token, None).await
}

pub async fn counts(app: &TestApp, token: &str) -> Value {
    app.api_get("/proposals/counts", token).await
}

/// The preview's row about `id` that changes `field`.
pub fn change<'a>(proposal: &'a Value, id: &str, field: &str) -> &'a Value {
    let rows = proposal["preview"]["rows"].as_array().unwrap();
    let found = rows
        .iter()
        .find(|row| row["id"] == id && row["field"] == field);
    found.unwrap_or_else(|| panic!("no {field} row about {id:?} in {}", proposal["preview"]))
}

/// The preview's row that leaves `id` alone, as its reason.
pub fn skip<'a>(proposal: &'a Value, id: &str) -> &'a Value {
    let rows = proposal["preview"]["rows"].as_array().unwrap();
    let found = rows.iter().find(|row| row["id"] == id);
    let row = found.unwrap_or_else(|| panic!("no row about {id:?} in {}", proposal["preview"]));
    &row["skipped"]
}

/// Takes an applied proposal back as a client would: the one ordinary request its `undo`
/// names.
pub async fn take_back(app: &TestApp, token: &str, undo: &Value) {
    let text = |field: &str| undo[field].as_str().unwrap().to_owned();
    let kind = undo["type"]
        .as_str()
        .unwrap_or_else(|| panic!("no undo: {undo}"));
    let (method, path, data) = match kind {
        "restore_transactions" => {
            let restore = json!({"action": {"type": "restore", "rows": undo["rows"]}});
            (Method::POST, "/transactions/bulk".to_owned(), Some(restore))
        }
        "split_apart" => {
            let path = format!("/transactions/{}/split-apart", text("transaction_id"));
            (Method::POST, path, None)
        }
        "delete_transaction" => {
            let path = format!("/transactions/{}", text("transaction_id"));
            (Method::DELETE, path, None)
        }
        "delete_rule" => (Method::DELETE, format!("/rules/{}", text("rule_id")), None),
        "restore_rule" => {
            let path = format!("/rules/{}", text("rule_id"));
            (Method::PUT, path, Some(undo["rule"].clone()))
        }
        "create_rule" => (
            Method::POST,
            "/rules".to_owned(),
            Some(undo["rule"].clone()),
        ),
        "delete_category" => {
            let path = format!("/categories/{}", text("category_id"));
            (Method::DELETE, path, None)
        }
        "rename_category" => {
            let path = format!("/categories/{}", text("category_id"));
            (Method::PATCH, path, Some(json!({"name": undo["name"]})))
        }
        "move_category" => {
            let path = format!("/categories/{}/move", text("category_id"));
            let place = json!({"group_id": undo["group_id"], "before_id": undo["before_id"]});
            (Method::POST, path, Some(place))
        }
        "set_budgeted" => {
            let (month, category) = (text("month"), text("category_id"));
            let path = format!("/months/{month}/categories/{category}");
            (
                Method::PATCH,
                path,
                Some(json!({"budgeted": undo["budgeted"]})),
            )
        }
        other => panic!("an undo this test cannot perform: {other}"),
    };
    app.api_ok(method, &path, token, data).await;
}

/// What most tests propose over: an account, two categories of one group and three
/// transactions without a category.
pub struct Budget {
    pub food: String,
    pub groceries: String,
    pub pets: String,
    pub rows: [String; 3],
}

pub async fn budget(app: &TestApp, token: &str) -> Budget {
    let checking = account(app, token, "Checking").await;
    let food = group(app, token, "Food").await;
    let groceries = category(app, token, &food, "Groceries").await;
    let pets = category(app, token, &food, "Pets").await;
    let rows = [
        entered(app, token, &checking, "Pelican Grocery", -1200).await,
        entered(app, token, &checking, "Fernhill Market", -3400).await,
        entered(app, token, &checking, "Harbor Vet", -4000).await,
    ];
    Budget {
        food,
        groceries,
        pets,
        rows,
    }
}

/// Files one transaction under a category outside any proposal: the budget moving on.
pub async fn file(app: &TestApp, token: &str, transaction: &str, category: &str) {
    let action = json!({"type": "set_category", "category_id": category});
    let body = json!({"ids": [transaction], "action": action});
    let done = app.api_ok(Method::POST, "/transactions/bulk", token, Some(body));
    assert_eq!(done.await["applied"], 1, "filing {transaction}");
}

/// A refusal of a POST without a body: its code.
pub async fn refused(app: &TestApp, token: &str, path: &str, status: StatusCode) -> String {
    app.api_refused(Method::POST, path, token, None, status)
        .await
}

/// The body of `POST /proposals/bulk`: one decision for these proposals.
pub fn decide(ids: &[&str], decision: &str) -> Value {
    json!({"ids": ids, "action": {"type": decision}})
}

/// Proposes `action`, proves that storing it left the budget alone, approves it and proves
/// nothing waits: the proposal as it was stored and the decision.
pub async fn carried(app: &TestApp, token: &str, action: Value) -> (Value, Value) {
    let before = snapshot(app, token).await;
    let made = proposed(app, token, action.clone()).await;
    assert_eq!(made["kind"], action["type"], "kind of {made}");
    assert_eq!(made["state"], "pending", "state of {made}");
    assert!(made["undo"].is_null(), "a pending proposal has no undo");
    let after = snapshot(app, token).await;
    assert_eq!(after, before, "creating a {} wrote", made["kind"]);
    let decision = approved(app, token, &id(&made)).await;
    assert_eq!(keys(&decision), ["pending", "proposal"], "decision shape");
    assert_eq!(decision["proposal"]["state"], "applied", "{decision}");
    assert_eq!(decision["pending"], 0, "{decision}");
    // What the approval answered is what the proposal now shows.
    let stored = shown(app, token, &id(&made)).await;
    assert_eq!(stored, decision["proposal"], "stored against answered");
    (made, decision)
}
