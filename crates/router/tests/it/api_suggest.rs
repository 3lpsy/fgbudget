//! The three suggestion routes through the real router, against the loopback fake of the
//! model: a person asks, the model proposes, and nothing is written to the budget. Every
//! payee, category and amount is invented.

use std::time::Duration;

use crate::support::api::HOME;
use crate::support::bridge::{worker, worker_set};
use crate::support::budget::sync_request;
use crate::support::{TestApp, ada};
use axum::http::{Method, StatusCode};
use chrono::{TimeDelta, Utc};
use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_inbox::InboxSettings;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const MISSING: StatusCode = StatusCode::NOT_FOUND;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
const LIMITED: StatusCode = StatusCode::TOO_MANY_REQUESTS;
const DRAFT: &str = "/transactions/suggestion";
const MANY: &str = "/transactions/suggestions";
const CHOICE: &str = "category_choice";

/// A server with one budget, an account and a category in it, and its sync group.
struct Home {
    app: TestApp,
    token: String,
    group: String,
    checking: String,
    food: String,
}

fn day(back: i64) -> String {
    let at = Utc::now() - TimeDelta::days(back);
    at.date_naive().format("%Y-%m-%d").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn account(app: &TestApp, token: &str, name: &str) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

async fn home() -> Home {
    let app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let (_, group) = app.uploaded(&token, HOME).await;
    let checking = account(&app, &token, "Checking").await;
    let made = json!({ "name": "Everyday" });
    let made = app.api_made("/category-groups", &token, made).await;
    let data = json!({"group_id": made["id"], "name": "Groceries"});
    let food = id(&app.api_made("/categories", &token, data).await);
    Home {
        app,
        token,
        group,
        checking,
        food,
    }
}

impl Home {
    fn entry(&self, payee: &str, amount: i64) -> Value {
        json!({
            "date": day(1), "account_id": self.checking, "payee_name": payee,
            "category_id": null, "amount": amount, "notes": "", "cleared": false,
            "transfer_account_id": null, "splits": [],
        })
    }

    /// A transaction a person entered without a category.
    async fn entered(&self, payee: &str, amount: i64) -> String {
        let data = self.entry(payee, amount);
        id(&self.app.api_made("/transactions", &self.token, data).await)
    }

    async fn row(&self, wanted: &str) -> Value {
        let page = self.app.api_get("/transactions?size=500", &self.token);
        let page = page.await;
        let rows = page["items"].as_array().unwrap();
        let found = rows.iter().find(|row| row["id"] == wanted);
        found.unwrap_or_else(|| panic!("no row {wanted}")).clone()
    }

    /// How many messages the budget's log holds: a write of any kind adds to it.
    async fn written(&self) -> usize {
        let everything = sync_request(HOME, &self.group, Vec::new());
        let synced = self.app.synced(&self.token, &everything).await;
        synced.messages.len()
    }

    async fn asked(&self, credential: &str, transaction: &str) -> Value {
        let path = format!("/transactions/{transaction}/suggestion");
        let asked = self.app.api_ok(Method::POST, &path, credential, None);
        asked.await
    }

    /// A refused request: its status' code and the message a person reads.
    async fn refused(
        &self,
        path: &str,
        data: Option<Value>,
        status: StatusCode,
    ) -> (String, String) {
        let reply = self.app.api(Method::POST, path, Some(&self.token), data);
        let reply = reply.await;
        assert_eq!(reply.status, status, "{path}: {}", reply.body);
        let envelope = reply.json();
        assert!(envelope["data"].is_null(), "{path}: {}", reply.body);
        let first = envelope["errors"].as_object().unwrap().values().next();
        let first = first.unwrap()[0].clone();
        let text = |field: &str| first[field].as_str().unwrap().to_owned();
        (text("code"), text("message"))
    }

    fn draft(&self, payee: &str) -> Value {
        json!({
            "payee_name": payee, "amount": -1250, "date": day(0),
            "account_id": self.checking, "notes": "",
        })
    }
}

fn says(model: &FakeModel, category: &str, confidence: u8) {
    let reply = json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
    model.reply(CHOICE, reply);
}

fn suggested(category: Option<(&str, &str)>, confidence: &str, reason: &str) -> Value {
    json!({
        "category_id": category.map(|(id, _)| id),
        "category_name": category.map(|(_, name)| name),
        "confidence": confidence, "reason": reason,
        "payee_id": null, "payee_name": null, "notes": null,
    })
}

#[tokio::test]
async fn suggest_confident_answer_is_high_and_writes_nothing_to_the_budget() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 92);
    let purchase = home.entered("Pelican Grocery", -1234).await;
    let before = home.written().await;

    let answer = home.asked(&home.token, &purchase).await;
    let groceries = Some((home.food.as_str(), "Groceries"));
    assert_eq!(answer, suggested(groceries, "high", "Looks like it"));
    assert_eq!(model.calls(CHOICE), 1);
    // The form is filled; the person files it.
    assert_eq!(home.written().await, before);
    assert_eq!(home.row(&purchase).await["category_id"], Value::Null);
}

#[tokio::test]
async fn suggest_unsure_answer_is_low() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 40);
    let purchase = home.entered("Pelican Grocery", -1234).await;

    let answer = home.asked(&home.token, &purchase).await;
    let groceries = Some((home.food.as_str(), "Groceries"));
    assert_eq!(answer, suggested(groceries, "low", "Looks like it"));
}

#[tokio::test]
async fn suggest_unknown_category_answers_no_category_and_says_why() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    let purchase = home.entered("Pelican Grocery", -1234).await;

    says(&model, "not-a-category", 99);
    let answer = home.asked(&home.token, &purchase).await;
    let unknown = "The model named a category this budget does not have";
    assert_eq!(answer, suggested(None, "low", unknown));

    says(&model, "none", 99);
    let answer = home.asked(&home.token, &purchase).await;
    let nothing = "The model found no category that fits";
    assert_eq!(answer, suggested(None, "low", nothing));
}

#[tokio::test]
async fn suggest_garbage_and_truncated_replies_are_502_model_unusable() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 92);
    let purchase = home.entered("Pelican Grocery", -1234).await;
    let path = format!("/transactions/{purchase}/suggestion");
    let unusable = (
        "model-unusable".to_owned(),
        "The model's reply could not be used".to_owned(),
    );

    // The first reply and its two retries are prose.
    model.garble(CHOICE, 3);
    let refused = home.refused(&path, None, StatusCode::BAD_GATEWAY).await;
    assert_eq!(refused, unusable);
    assert_eq!(model.calls(CHOICE), 3);
    // Cut at the token limit, and twice more with more room.
    model.truncate(CHOICE, 3);
    let refused = home.refused(&path, None, StatusCode::BAD_GATEWAY).await;
    assert_eq!(refused, unusable);
    // The next reply is whole and is taken.
    let answer = home.asked(&home.token, &purchase).await;
    assert_eq!(answer["category_id"], home.food.as_str());
}

#[tokio::test]
async fn suggest_model_down_is_503_model_unavailable() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 92);
    let purchase = home.entered("Pelican Grocery", -1234).await;
    let path = format!("/transactions/{purchase}/suggestion");

    model.fail(Some(503));
    let down = StatusCode::SERVICE_UNAVAILABLE;
    let (code, message) = home.refused(&path, None, down).await;
    assert_eq!(code, "model-unavailable");
    assert_eq!(message, "The model could not be reached");
    assert_eq!(home.row(&purchase).await["category_id"], Value::Null);
}

#[tokio::test]
async fn suggest_model_too_slow_is_503_model_unavailable_in_time_words() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    let timeout = Duration::from_millis(200);
    let bridge = worker_set(&home.app, &model, timeout, InboxSettings::default());
    home.app.set_bridge(bridge);
    says(&model, &home.food, 92);
    let purchase = home.entered("Pelican Grocery", -1234).await;
    let path = format!("/transactions/{purchase}/suggestion");

    model.stall(Some(Duration::from_secs(3)));
    let down = StatusCode::SERVICE_UNAVAILABLE;
    let (code, message) = home.refused(&path, None, down).await;
    assert_eq!(code, "model-unavailable");
    assert_eq!(message, "The model did not answer in time");
}

#[tokio::test]
async fn suggest_without_a_model_is_409_feature_disabled_on_all_three() {
    let mut home = home().await;
    let purchase = home.entered("Pelican Grocery", -1234).await;
    let one = format!("/transactions/{purchase}/suggestion");
    let draft = home.draft("Pelican Grocery");
    let many = json!({ "ids": [purchase] });

    // A server built without the bridge, then one with it and no model.
    for round in 0..2 {
        for (path, data) in [
            (one.as_str(), None),
            (DRAFT, Some(draft.clone())),
            (MANY, Some(many.clone())),
        ] {
            let (code, _) = home.refused(path, data, CONFLICT).await;
            assert_eq!(code, "feature-disabled", "round {round} {path}");
        }
        home.app.set_bridge(worker(&home.app, false, None));
    }
}

#[tokio::test]
async fn suggest_draft_is_checked_like_an_entry_and_names_a_known_payee() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 92);
    let earlier = home.entered("Pelican Grocery", -1234).await;
    let payee = home.row(&earlier).await["payee_id"].clone();
    let before = home.written().await;

    // The typed name finds the budget's payee, case aside.
    let draft = Some(home.draft("pelican grocery"));
    let post = Method::POST;
    let answer = home.app.api_ok(post.clone(), DRAFT, &home.token, draft);
    let answer = answer.await;
    let groceries = Some((home.food.as_str(), "Groceries"));
    let mut wanted = suggested(groceries, "high", "Looks like it");
    wanted["payee_id"] = payee;
    wanted["payee_name"] = json!("Pelican Grocery");
    assert_eq!(answer, wanted);
    // A name the budget does not have is asked about all the same, and makes no payee.
    let draft = Some(home.draft("Heron Hardware"));
    let answer = home.app.api_ok(post, DRAFT, &home.token, draft).await;
    assert_eq!(answer, suggested(groceries, "high", "Looks like it"));
    assert_eq!(home.written().await, before);
    let payees = home.app.api_get("/payees", &home.token).await;
    let mut payees = payees.as_array().unwrap().iter();
    assert!(payees.all(|payee| payee["name"] != "Heron Hardware"));

    let mut undated = home.draft("Heron Hardware");
    undated["date"] = json!("yesterday");
    let mut nowhere = home.draft("Heron Hardware");
    nowhere["account_id"] = json!("no-such-account");
    let mut extra = home.draft("Heron Hardware");
    extra["category_id"] = json!(home.food);
    let calls = model.calls(CHOICE);
    assert_eq!(home.refused(DRAFT, Some(undated), BAD).await.0, "invalid");
    assert_eq!(
        home.refused(DRAFT, Some(nowhere), MISSING).await.0,
        "exists"
    );
    assert_eq!(
        home.refused(DRAFT, Some(home.draft(" ")), BAD).await.0,
        "invalid"
    );
    assert_eq!(home.refused(DRAFT, Some(extra), BAD).await.0, "parsing");
    assert_eq!(model.calls(CHOICE), calls);
}

#[tokio::test]
async fn suggest_many_answers_each_id_in_order_with_its_own_error() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 92);
    let savings = account(&home.app, &home.token, "Savings").await;
    let plain = home.entered("Pelican Grocery", -1234).await;
    let mut moved = home.entry("", -5000);
    moved["transfer_account_id"] = json!(savings);
    let transfer = id(&home.app.api_made("/transactions", &home.token, moved).await);
    let mut parts = home.entry("Heron Hardware", -900);
    parts["splits"] = json!([
        {"category_id": home.food, "amount": -400, "notes": ""},
        {"category_id": home.food, "amount": -500, "notes": ""},
    ]);
    let split = id(&home.app.api_made("/transactions", &home.token, parts).await);
    let before = home.written().await;

    let ids = json!({ "ids": [plain, transfer, "no-such-row", split, plain] });
    let post = Method::POST;
    let answer = home.app.api_ok(post, MANY, &home.token, Some(ids)).await;
    let groceries = Some((home.food.as_str(), "Groceries"));
    let wanted = json!({ "items": [
        {"id": plain, "suggestion": suggested(groceries, "high", "Looks like it"), "error": null},
        {"id": transfer, "suggestion": null, "error": "not_applicable"},
        {"id": "no-such-row", "suggestion": null, "error": "not_found"},
        {"id": split, "suggestion": null, "error": "not_applicable"},
    ]});
    assert_eq!(answer, wanted);
    assert_eq!(model.calls(CHOICE), 1);
    assert_eq!(home.written().await, before);

    // Alone, the same rows are the request's own error.
    let one = |row: &str| format!("/transactions/{row}/suggestion");
    let (code, message) = home.refused(&one(&transfer), None, BAD).await;
    assert_eq!(code, "invalid");
    assert_eq!(message, "A transfer has no category to suggest");
    assert_eq!(home.refused(&one(&split), None, BAD).await.0, "invalid");
    let unknown = home.refused(&one("no-such-row"), None, MISSING).await;
    assert_eq!(unknown.0, "exists");
    let nothing = Some(json!({ "ids": [] }));
    assert_eq!(home.refused(MANY, nothing, BAD).await.0, "invalid");
    assert_eq!(model.calls(CHOICE), 1);
}

#[tokio::test]
async fn suggest_many_stops_asking_a_model_that_is_down() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    says(&model, &home.food, 92);
    let first = home.entered("Pelican Grocery", -1234).await;
    let second = home.entered("Heron Hardware", -900).await;

    model.fail(Some(503));
    let ids = json!({ "ids": [first, second] });
    let post = Method::POST;
    let answer = home.app.api_ok(post, MANY, &home.token, Some(ids)).await;
    let wanted = json!({ "items": [
        {"id": first, "suggestion": null, "error": "model-unavailable"},
        {"id": second, "suggestion": null, "error": "model-unavailable"},
    ]});
    assert_eq!(answer, wanted);
    assert_eq!(model.calls(CHOICE), 1);
}

#[tokio::test]
async fn suggest_per_minute_cap_answers_429_with_retry_after() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    let settings = InboxSettings {
        suggest_per_minute: 3,
        ..InboxSettings::default()
    };
    let timeout = Duration::from_secs(30);
    let bridge = worker_set(&home.app, &model, timeout, settings);
    home.app.set_bridge(bridge);
    says(&model, &home.food, 92);
    let first = home.entered("Pelican Grocery", -1234).await;
    let second = home.entered("Heron Hardware", -900).await;

    home.asked(&home.token, &first).await;
    // Each row the model is asked about counts; one that is not asked about does not.
    let ids = json!({ "ids": [first, "no-such-row", second] });
    let post = Method::POST;
    let token = Some(home.token.as_str());
    let many = home.app.api_ok(post.clone(), MANY, &home.token, Some(ids));
    assert_eq!(many.await["items"].as_array().unwrap().len(), 3);
    assert_eq!(model.calls(CHOICE), 3);

    let path = format!("/transactions/{first}/suggestion");
    let reply = home.app.api(post.clone(), &path, token, None).await;
    assert_eq!(reply.status, LIMITED, "{}", reply.body);
    assert_eq!(reply.json()["errors"]["request"][0]["code"], "rate_limited");
    let wait: u32 = reply.headers["retry-after"]
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert!((1..=60).contains(&wait), "{wait}");
    assert_eq!(model.calls(CHOICE), 3);
    // More rows than a minute holds can never be asked about at once.
    let ids = json!({ "ids": ["a", "b", "c", "d"] });
    assert_eq!(home.refused(MANY, Some(ids), BAD).await.0, "invalid");
}

#[tokio::test]
async fn suggest_keeps_the_answer_on_the_open_inbox_item_except_for_a_read_only_key() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    let bridge = worker(&home.app, false, Some(&model));
    home.app.set_bridge(bridge.clone());
    let purchase = home.entered("Pelican Grocery", -1234).await;
    // The model is down while the inbox is filled, so the item opens with nothing to show.
    model.fail(Some(503));
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    let shown = |inbox: Value| {
        let items = inbox["items"].as_array().unwrap();
        let found = items
            .iter()
            .find(|item| item["transaction"]["id"] == purchase);
        found.unwrap()["suggestion"].clone()
    };
    let inbox = home.app.api_get("/inbox", &home.token).await;
    assert_eq!(shown(inbox), Value::Null);
    model.fail(None);
    says(&model, &home.food, 92);
    let before = home.written().await;

    // A key that only reads may ask, and leaves the item as it was.
    let key = home.app.key(&home.token, true).await;
    let answer = home.asked(&key, &purchase).await;
    assert_eq!(answer["category_id"], home.food.as_str());
    let inbox = home.app.api_get("/inbox", &home.token).await;
    assert_eq!(shown(inbox), Value::Null);

    let answer = home.asked(&home.token, &purchase).await;
    assert_eq!(answer["confidence"], "high");
    let inbox = home.app.api_get("/inbox", &home.token).await;
    assert_eq!(inbox["counts"]["categorize"], 1);
    let kept = json!({
        "category_id": home.food, "category_name": "Groceries", "confidence": "high",
        "reason": "Looks like it",
    });
    assert_eq!(shown(inbox), kept);
    // The item is the only thing that changed: the budget was not written.
    assert_eq!(home.written().await, before);
    assert_eq!(home.row(&purchase).await["category_id"], Value::Null);
}

#[tokio::test]
async fn rescan_refreshes_settled_items_without_filing_and_keeps_failure_answers() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    let bridge = worker(&home.app, false, Some(&model));
    home.app.set_bridge(bridge.clone());
    let purchase = home.entered("Pelican Grocery", -1234).await;
    says(&model, &home.food, 92);
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    let initial = home.app.api_get("/inbox", &home.token).await;
    let item = initial["items"][0].clone();
    let body = json!({"ids": [item["id"], item["id"]]});
    let before = home.written().await;
    model.fail(Some(503));
    let failed = home
        .app
        .api_ok(
            Method::POST,
            "/inbox/rescan",
            &home.token,
            Some(body.clone()),
        )
        .await;
    assert_eq!(failed["refreshed"], 0);
    assert_eq!(failed["skipped"][0]["reason"], "model_failed");
    let kept = home.app.api_get("/inbox", &home.token).await;
    assert_eq!(kept["items"][0]["suggestion"], item["suggestion"]);
    model.fail(None);
    says(&model, "none", 99);
    let done = home
        .app
        .api_ok(
            Method::POST,
            "/inbox/rescan",
            &home.token,
            Some(body.clone()),
        )
        .await;
    assert_eq!(done["refreshed"], 1);
    assert_eq!(done["skipped"], json!([]));
    let refreshed = home.app.api_get("/inbox", &home.token).await;
    assert!(refreshed["items"][0]["suggestion"].is_null());
    assert_eq!(home.written().await, before);
    assert!(home.row(&purchase).await["category_id"].is_null());
    home.app
        .api_ok(
            Method::POST,
            "/inbox/bulk",
            &home.token,
            Some(json!({"ids":[item["id"]],"action":{"type":"dismiss"}})),
        )
        .await;
    let calls = model.calls(CHOICE);
    let done = home
        .app
        .api_ok(Method::POST, "/inbox/rescan", &home.token, Some(body))
        .await;
    assert_eq!(done["refreshed"], 0);
    assert_eq!(done["skipped"][0]["reason"], "not_found");
    assert_eq!(model.calls(CHOICE), calls);
}

#[tokio::test]
async fn rescan_requires_write_access_and_valid_nonempty_ids() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    let key = home.app.key(&home.token, true).await;
    let body = json!({"ids": ["00000000-0000-4000-8000-000000000001"]});
    home.app
        .api_refused(
            Method::POST,
            "/inbox/rescan",
            &key,
            Some(body),
            StatusCode::FORBIDDEN,
        )
        .await;
    for body in [
        json!({"ids": []}),
        json!({"ids": ["\n"]}),
        json!({"ids": [], "unexpected": true}),
    ] {
        home.app
            .api_refused(Method::POST, "/inbox/rescan", &home.token, Some(body), BAD)
            .await;
    }
    assert_eq!(model.calls(CHOICE), 0);
}

#[tokio::test]
async fn rescan_refuses_an_inaccessible_budget_and_oversized_selection() {
    let (mut home, model) = (home().await, FakeModel::start().await);
    home.app.set_bridge(worker(&home.app, false, Some(&model)));
    let user = json!({"userName": "bo", "displayName": "Bo", "role": "BASIC", "enabled": true});
    assert_eq!(
        home.app
            .post("/admin/users", Some(&home.token), user)
            .await
            .status,
        StatusCode::OK
    );
    let other = home
        .app
        .sign_in(json!({"sub": "77aa", "preferred_username": "bo"}))
        .await;
    let body = json!({"ids": ["00000000-0000-4000-8000-000000000001"]});
    home.app
        .api_refused(
            Method::POST,
            &format!("/inbox/rescan?budget={HOME}"),
            &other,
            Some(body),
            StatusCode::NOT_FOUND,
        )
        .await;
    let ids: Vec<String> = (0..21)
        .map(|n| format!("00000000-0000-4000-8000-{n:012}"))
        .collect();
    home.app
        .api_refused(
            Method::POST,
            "/inbox/rescan",
            &home.token,
            Some(json!({"ids": ids})),
            BAD,
        )
        .await;
    assert_eq!(model.calls(CHOICE), 0);
}
