//! Bank connections, the inbox and the receipt inbox through the real router, against the
//! loopback fakes of the bank bridge and the model. Every bank, payee and amount is invented.

use crate::support::api::{HOME, find, household, keys};
use crate::support::bridge::{capture, until, worker};
use crate::support::{TestApp, three_users};
use axum::http::{Method, StatusCode};
use chrono::{TimeDelta, Utc};
use fgbudget_bridge_fixtures::{
    FakeBank, FakeModel, bank_account, bank_account_at, bank_transaction,
};
use fgbudget_inbox::{DuplicatePair, ReceiptFacts, ReceiptLineFacts};
use fgbudget_queries::grant_file_access;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const DENIED: StatusCode = StatusCode::FORBIDDEN;
const MISSING: StatusCode = StatusCode::NOT_FOUND;
const CONFLICT: StatusCode = StatusCode::CONFLICT;
/// Bo's budget, in the tests about who may manage a bank.
const SHARED: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c5d";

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

/// A category of a new group, by name.
async fn category(app: &TestApp, token: &str, name: &str) -> String {
    let group = json!({ "name": format!("{name} group") });
    let group = id(&app.api_made("/category-groups", token, group).await);
    let data = json!({"group_id": group, "name": name});
    id(&app.api_made("/categories", token, data).await)
}

/// A transaction a person entered without a category.
async fn entered(app: &TestApp, token: &str, account: &str, payee: &str, amount: i64) -> String {
    let data = json!({
        "date": day(1), "account_id": account, "payee_name": payee, "category_id": null,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    });
    id(&app.api_made("/transactions", token, data).await)
}

async fn resolve(app: &TestApp, token: &str, item: &str, answer: Value) -> Value {
    let path = format!("/inbox/{item}/resolution");
    app.api_ok(Method::POST, &path, token, Some(answer)).await
}

/// The inbox item about one transaction.
async fn item_of(app: &TestApp, token: &str, transaction: &str) -> Value {
    let inbox = app.api_get("/inbox", token).await;
    let items = inbox["items"].as_array().unwrap();
    let found = items
        .iter()
        .find(|item| item["transaction"]["id"] == transaction);
    found
        .unwrap_or_else(|| panic!("no item for {transaction} in {inbox}"))
        .clone()
}

async fn transaction(app: &TestApp, token: &str, wanted: &str) -> Option<Value> {
    let page = app.api_get("/transactions?size=500", token).await;
    let items = page["items"].as_array().unwrap();
    items.iter().find(|row| row["id"] == wanted).cloned()
}

#[tokio::test]
async fn bridge_connect_link_and_sync_import_transactions_and_open_an_inbox_item() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bank = FakeBank::start().await;
    app.set_bridge(worker(&app, true, None));
    let checking = account(&app, &token, "Checking").await;
    let food = category(&app, &token, "Groceries").await;

    let data = json!({ "setup_token": bank.token() });
    let made = app.api_made("/bank-connections", &token, data).await;
    let shape = [
        "account_ids",
        "feeds",
        "id",
        "institution",
        "institutions",
        "last_sync_at",
        "message",
        "request_frees_at",
        "requests_limit",
        "requests_used",
        "state",
    ];
    assert_eq!(keys(&made), shape);
    // The day's requests are counted against the server's limit.
    assert!(made["requests_limit"].as_u64() > Some(0), "{made}");
    assert!(made["requests_used"].as_u64() <= made["requests_limit"].as_u64());
    assert_eq!(
        (&made["state"], &made["account_ids"]),
        (&json!("ok"), &json!([]))
    );
    let connection = id(&made);
    let listed = app.api_get("/bank-connections", &token).await;
    assert_eq!(listed["enabled"], true);
    assert_eq!(listed["connections"], json!([made]));

    let purchase = bank_transaction("T-1", &day(1), "-12.34", "Pelican Grocery");
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "88.00",
        vec![purchase],
    )]);
    let offered_path = format!("/bank-connections/{connection}/accounts");
    let offered = app.api_get(&offered_path, &token).await;
    assert_eq!(
        offered,
        json!({"enabled": true, "waiting": false, "retry_after_secs": null, "accounts": [{
            "external_id": "ACT-1", "name": "Everyday Checking",
            "institution": "Harbor Credit Union", "institution_domain": "harbor.example.test",
            "currency": "USD", "balance": 8800,
            "account_id": null, "sync_start": null,
        }]})
    );

    // A week fits one request to the bridge; the default 90 days would take two.
    let link_path = format!("/bank-connections/{connection}/links/ACT-1");
    let link = json!({
        "account_id": checking, "external_name": "Everyday Checking", "sync_start": day(7),
    });
    app.api_ok(Method::PUT, &link_path, &token, Some(link.clone()))
        .await;
    let offered = app.api_get(&offered_path, &token).await;
    assert_eq!(offered["accounts"][0]["account_id"], checking);
    assert_eq!(offered["accounts"][0]["sync_start"], day(7));
    let accounts = app.api_get("/accounts", &token).await;
    let sync = &find(&accounts, "id", &checking)["sync"];
    assert_eq!(
        (&sync["state"], &sync["connection_id"]),
        (&json!("ok"), &json!(connection))
    );
    for (body, status) in [
        (
            json!({"account_id": "nowhere", "external_name": "Everyday Checking"}),
            MISSING,
        ),
        (
            json!({"account_id": checking, "external_name": "Everyday Checking",
                "sync_start": "next week"}),
            BAD,
        ),
        (json!({"account_id": checking, "external_name": ""}), BAD),
    ] {
        app.api_refused(Method::PUT, &link_path, &token, Some(body), status)
            .await;
    }

    let asked = app
        .api_ok(Method::POST, "/bank-connections/sync", &token, None)
        .await;
    assert_eq!(asked, json!({"state": "started", "retry_after_secs": null}));
    let counts = until(&app, "/inbox/counts", &token, |counts| counts["total"] == 1).await;
    assert_eq!(
        counts,
        json!({"total": 1, "categorize": 1, "receipts": 0, "duplicates": 0})
    );
    // The purchase, and under it the starting balance that brings Checking to the bank's 88.00.
    let page = app.api_get("/transactions", &token).await;
    let imported = &page["items"][0];
    assert_eq!(page["items"].as_array().unwrap().len(), 2);
    let starting = &page["items"][1];
    assert_eq!(
        (&starting["amount"], &starting["payee_name"]),
        (&json!(10034), &json!("Starting Balance"))
    );
    assert_eq!(starting["cleared"], true);
    assert_eq!(
        (
            &imported["amount"],
            &imported["payee_name"],
            &imported["account_id"]
        ),
        (&json!(-1234), &json!("Pelican Grocery"), &json!(checking))
    );
    assert_eq!(
        (
            &imported["imported"],
            &imported["pending"],
            &imported["cleared"]
        ),
        (&json!(true), &json!(false), &json!(true))
    );
    let accounts = app.api_get("/accounts", &token).await;
    let synced = find(&accounts, "id", &checking);
    assert!(synced["sync"]["last_sync_at"].is_i64(), "{synced}");
    assert_eq!(
        (&synced["balance"], &synced["pending_count"]),
        (&json!(8800), &json!(0))
    );
    assert_eq!(
        (
            &synced["sync"]["bank_balance"],
            &synced["sync"]["difference"]
        ),
        (&json!(8800), &json!(0))
    );
    assert!(synced["sync"]["bank_balance_at"].is_i64(), "{synced}");
    // How fresh the bridge's data was, per linked account: here it keeps up.
    let listed = app.api_get("/bank-connections", &token).await;
    let feed = &listed["connections"][0]["feeds"][0];
    assert_eq!(
        (&feed["account_id"], &feed["behind"]),
        (&json!(checking), &json!(false))
    );
    assert!(feed["bank_data_at"].is_i64(), "{listed}");
    assert!(feed["last_change_at"].is_i64(), "{listed}");

    // Inside the server's gap nothing starts, and the answer says when to ask again.
    let again = until(&app, "/bank-connections", &token, |listed| {
        listed["connections"][0]["state"] == "ok"
    });
    again.await;
    let asked_before = bank.queries().len();
    let mut asked = json!(null);
    for _ in 0..100 {
        let path = "/bank-connections/sync";
        asked = app.api_ok(Method::POST, path, &token, None).await;
        if asked["state"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(asked["state"], "waiting", "{asked}");
    let wait = asked["retry_after_secs"].as_u64().unwrap();
    assert!((1..=900).contains(&wait), "{asked}");
    assert_eq!(
        bank.queries().len(),
        asked_before,
        "the bank was not asked again"
    );

    // Without a model or a history the item is a transaction to file by hand.
    let inbox = app.api_get("/inbox", &token).await;
    assert_eq!(keys(&inbox), ["counts", "enabled", "items"]);
    assert_eq!(inbox["enabled"], true);
    let item = &inbox["items"][0];
    assert_eq!(keys(item), ["id", "kind", "suggestion", "transaction"]);
    assert_eq!(
        (&item["kind"], &item["suggestion"]),
        (&json!("categorize"), &json!(null))
    );
    assert_eq!(item["transaction"], *imported);
    let answer = json!({"action": "categorize", "category_id": food, "always": true});
    let after = resolve(&app, &token, item["id"].as_str().unwrap(), answer.clone()).await;
    assert_eq!(
        after,
        json!({"total": 0, "categorize": 0, "receipts": 0, "duplicates": 0})
    );
    let filed = transaction(&app, &token, imported["id"].as_str().unwrap()).await;
    assert_eq!(filed.unwrap()["category_id"], food);
    assert_eq!(
        app.api_get("/rules", &token)
            .await
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let path = format!("/inbox/{}/resolution", item["id"].as_str().unwrap());
    app.api_refused(Method::POST, &path, &token, Some(answer), MISSING)
        .await;

    app.api_ok(Method::DELETE, &link_path, &token, None).await;
    app.api_refused(Method::DELETE, &link_path, &token, None, MISSING)
        .await;
    let accounts = app.api_get("/accounts", &token).await;
    assert_eq!(find(&accounts, "id", &checking)["sync"]["state"], "manual");
    let path = format!("/bank-connections/{connection}");
    app.api_ok(Method::DELETE, &path, &token, None).await;
    app.api_refused(Method::DELETE, &path, &token, None, MISSING)
        .await;
    let listed = app.api_get("/bank-connections", &token).await;
    assert_eq!(listed, json!({"enabled": true, "connections": []}));
    // What the bank brought stays.
    assert_eq!(
        app.api_get("/transactions", &token).await["items"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn bridge_institutions_of_a_two_bank_connection_are_null_until_a_sync_fills_them() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bank = FakeBank::start().await;
    app.set_bridge(worker(&app, true, None));
    let checking = account(&app, &token, "Checking").await;
    let card = account(&app, &token, "Travel Card").await;
    let data = json!({ "setup_token": bank.token() });
    let made = app.api_made("/bank-connections", &token, data).await;
    assert_eq!(
        (&made["institution"], &made["institutions"]),
        (&json!("SimpleFIN connection"), &json!([]))
    );
    let connection = id(&made);
    bank.set_accounts(vec![
        bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new()),
        bank_account_at(
            "Kestrel Card",
            Some("kestrel.example.test"),
            "ACT-2",
            "Travel Card",
            "-45.10",
            Vec::new(),
        ),
    ]);

    // Linked before the bank's list was read, as a link made before institutions were kept.
    for (external, name, budget_account) in [
        ("ACT-1", "Everyday Checking", &checking),
        ("ACT-2", "Travel Card", &card),
    ] {
        let path = format!("/bank-connections/{connection}/links/{external}");
        let link = json!({
            "account_id": budget_account, "external_name": name, "sync_start": day(7),
        });
        app.api_ok(Method::PUT, &path, &token, Some(link)).await;
    }
    let listed = app.api_get("/bank-connections", &token).await;
    let one = &listed["connections"][0];
    assert_eq!(
        (&one["institution"], &one["institutions"]),
        (&json!("SimpleFIN connection"), &json!([]))
    );
    let accounts = app.api_get("/accounts", &token).await;
    for linked in [&checking, &card] {
        let sync = &find(&accounts, "id", linked)["sync"];
        assert_eq!(
            (&sync["state"], &sync["institution"]),
            (&json!("ok"), &json!(null))
        );
    }

    // The bank's own list names each account's institution, linked or not.
    let path = format!("/bank-connections/{connection}/accounts");
    let offered = app.api_get(&path, &token).await;
    let of = |index: usize| {
        let account = &offered["accounts"][index];
        (
            account["institution"].clone(),
            account["institution_domain"].clone(),
        )
    };
    assert_eq!(
        of(0),
        (json!("Harbor Credit Union"), json!("harbor.example.test"))
    );
    assert_eq!(
        of(1),
        (json!("Kestrel Card"), json!("kestrel.example.test"))
    );

    app.api_ok(Method::POST, "/bank-connections/sync", &token, None)
        .await;
    let listed = until(&app, "/bank-connections", &token, |listed| {
        let one = &listed["connections"][0];
        one["state"] == "ok" && one["institutions"] != json!([])
    })
    .await;
    let one = &listed["connections"][0];
    assert_eq!(one["institution"], "Harbor Credit Union, Kestrel Card");
    assert_eq!(
        one["institutions"],
        json!([
            {"name": "Harbor Credit Union", "domain": "harbor.example.test", "account_count": 1},
            {"name": "Kestrel Card", "domain": "kestrel.example.test", "account_count": 1},
        ])
    );
    let accounts = app.api_get("/accounts", &token).await;
    let institution = |linked: &str| find(&accounts, "id", linked)["sync"]["institution"].clone();
    assert_eq!(
        (institution(&checking), institution(&card)),
        (json!("Harbor Credit Union"), json!("Kestrel Card"))
    );
}

#[tokio::test]
async fn bridge_inbox_suggestions_are_accepted_in_a_batch_and_low_ones_are_skipped() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let bridge = worker(&app, false, Some(&model));
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "Checking").await;
    let food = category(&app, &token, "Groceries").await;
    let pets = category(&app, &token, "Pets").await;

    let says = |category: &str, confidence: u8| {
        let reply =
            json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
        model.reply("category_choice", reply);
    };
    says(&food, 92);
    let grocer = entered(&app, &token, &checking, "Pelican Grocery", -1234).await;
    let market = entered(&app, &token, &checking, "Fernhill Market", -2200).await;
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    says(&pets, 40);
    let vet = entered(&app, &token, &checking, "Harbor Vet", -4000).await;
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();

    let sure = item_of(&app, &token, &grocer).await;
    assert_eq!(
        sure["suggestion"],
        json!({"category_id": food, "category_name": "Groceries", "confidence": "high",
               "reason": "Looks like it"})
    );
    let unsure = item_of(&app, &token, &vet).await;
    assert_eq!(unsure["suggestion"]["confidence"], "low");
    let other = item_of(&app, &token, &market).await;

    // An answer of another kind does not fit, and changes nothing.
    let path = format!("/inbox/{}/resolution", id(&sure));
    for answer in [
        json!({"action": "merge"}),
        json!({"action": "reject_receipt"}),
    ] {
        app.api_refused(Method::POST, &path, &token, Some(answer), BAD)
            .await;
    }

    let ids = json!({"ids": [id(&sure), id(&unsure), id(&other), "no-such-item"]});
    let accepted = app
        .api_ok(Method::POST, "/inbox/accept", &token, Some(ids))
        .await;
    assert_eq!(
        accepted,
        json!({"accepted": 2,
               "counts": {"total": 1, "categorize": 1, "receipts": 0, "duplicates": 0}})
    );
    for filed in [&grocer, &market] {
        let row = transaction(&app, &token, filed).await.unwrap();
        assert_eq!(row["category_id"], food);
    }
    assert_eq!(
        transaction(&app, &token, &vet).await.unwrap()["category_id"],
        json!(null)
    );
    let too_many: Vec<String> = (0..201).map(|n| format!("item-{n}")).collect();
    let data = Some(json!({ "ids": too_many }));
    app.api_refused(Method::POST, "/inbox/accept", &token, data, BAD)
        .await;

    let state = app.api_get("/categorizer", &token).await;
    assert_eq!(
        state,
        json!({"enabled": true, "model": "invented-model", "sure_confidence": 80,
               "auto_apply": false, "auto_apply_confidence": 90})
    );
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(
        about.json()["data"]["features"],
        json!({"worker": false, "bank_sync": false, "categorizer": true, "auto_apply": false,
               "receipts": false, "backups": false, "tracing": false, "rum": false,
               "proposals": false, "recurring": false, "mail": false, "reference": false, "mcp": false, "assistant": false})
    );
}

#[tokio::test]
async fn bridge_inbox_duplicates_and_receipts_resolve_each_way() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bridge = worker(&app, false, None);
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "Checking").await;
    let pets = category(&app, &token, "Pets").await;
    let food = category(&app, &token, "Groceries").await;
    let inbox = bridge.inbox();

    // Two possible duplicates: one merged, one kept as two.
    let mut pairs = Vec::new();
    for amount in [-4500, -7000] {
        let bank = entered(&app, &token, &checking, "Harbor Vet", amount).await;
        let data = json!({
            "date": day(2), "account_id": checking, "payee_name": "Harbor Vet",
            "category_id": pets, "amount": amount + 500, "notes": "", "cleared": false,
            "transfer_account_id": null, "splits": [],
        });
        let typed = id(&app.api_made("/transactions", &token, data).await);
        pairs.push((bank, typed));
    }
    let found: Vec<DuplicatePair> = pairs
        .iter()
        .map(|(bank, typed)| DuplicatePair {
            bank_transaction: bank.clone(),
            entered_transaction: typed.clone(),
            is_transfer: false,
        })
        .collect();
    assert_eq!(
        inbox
            .open_duplicates(HOME, &found, Utc::now())
            .await
            .unwrap(),
        2
    );
    let (merged_bank, merged_typed) = &pairs[0];
    let item = item_of(&app, &token, merged_bank).await;
    assert_eq!(
        keys(&item),
        ["entered_by", "id", "kind", "link", "other", "transaction"]
    );
    assert_eq!(
        (&item["kind"], &item["entered_by"], &item["link"]),
        (&json!("duplicate"), &json!(null), &json!("merge"))
    );
    assert_eq!(item["other"]["id"], *merged_typed);
    let after = resolve(&app, &token, &id(&item), json!({"action": "merge"})).await;
    assert_eq!(after["duplicates"], 1);
    let kept = transaction(&app, &token, merged_bank).await.unwrap();
    assert_eq!(
        (&kept["amount"], &kept["category_id"]),
        (&json!(-4500), &json!(pets))
    );
    assert!(transaction(&app, &token, merged_typed).await.is_none());
    let (both_bank, both_typed) = &pairs[1];
    let item = item_of(&app, &token, both_bank).await;
    let after = resolve(&app, &token, &id(&item), json!({"action": "keep_both"})).await;
    assert_eq!(after["duplicates"], 0);
    assert!(transaction(&app, &token, both_typed).await.is_some());

    // Three receipts: split by its lines, kept whole, and rejected.
    let mut charges = Vec::new();
    for (number, payee) in ["Fernhill Market", "Lantern Cafe", "Pelican Grocery"]
        .into_iter()
        .enumerate()
    {
        let charge = entered(&app, &token, &checking, payee, -1234).await;
        let lines = [("Oat milk", 800), ("Cat treats", 400)];
        let facts = ReceiptFacts {
            receipt_id: format!("receipt-{number}"),
            merchant: payee.to_owned(),
            reference: (number == 0).then(|| "order 4471".to_owned()),
            lines: lines
                .into_iter()
                .map(|(description, amount)| ReceiptLineFacts {
                    description: description.to_owned(),
                    amount,
                })
                .collect(),
            total: 1234,
        };
        let opened = inbox.open_receipt(HOME, &charge, facts, Utc::now()).await;
        assert!(opened.unwrap());
        charges.push(charge);
    }
    let item = item_of(&app, &token, &charges[0]).await;
    assert_eq!(keys(&item), ["id", "kind", "receipt", "transaction"]);
    assert_eq!(
        item["receipt"],
        json!({"merchant": "Fernhill Market", "reference": "order 4471", "extra": 34,
               "total": 1234, "lines": [
            {"description": "Oat milk", "amount": 800, "category_id": null,
             "category_name": null},
            {"description": "Cat treats", "amount": 400, "category_id": null,
             "category_name": null}]})
    );
    let path = format!("/inbox/{}/resolution", id(&item));
    let uneven = json!({"action": "split_by_receipt", "splits": [
        {"category_id": food, "amount": -800, "notes": ""},
        {"category_id": pets, "amount": -400, "notes": ""}]});
    app.api_refused(Method::POST, &path, &token, Some(uneven), BAD)
        .await;
    let split = json!({"action": "split_by_receipt", "splits": [
        {"category_id": food, "amount": -817, "notes": "Oat milk"},
        {"category_id": pets, "amount": -417, "notes": "Cat treats"}]});
    let after = resolve(&app, &token, &id(&item), split).await;
    assert_eq!(after["receipts"], 2);
    let parts = transaction(&app, &token, &charges[0]).await.unwrap();
    let amounts: Vec<i64> = parts["splits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["amount"].as_i64().unwrap())
        .collect();
    assert_eq!(amounts.iter().sum::<i64>(), -1234, "{parts}");
    assert_eq!(amounts.len(), 2);

    let item = item_of(&app, &token, &charges[1]).await;
    assert_eq!(item["receipt"]["reference"], json!(null));
    let whole = json!({"action": "keep_whole", "category_id": food});
    assert_eq!(
        resolve(&app, &token, &id(&item), whole).await["receipts"],
        1
    );
    let row = transaction(&app, &token, &charges[1]).await.unwrap();
    assert_eq!(
        (&row["category_id"], &row["splits"]),
        (&json!(food), &json!([]))
    );

    let item = item_of(&app, &token, &charges[2]).await;
    let rejected = resolve(
        &app,
        &token,
        &id(&item),
        json!({"action": "reject_receipt"}),
    )
    .await;
    assert_eq!(rejected["total"], 0);
    let row = transaction(&app, &token, &charges[2]).await.unwrap();
    assert_eq!(row["category_id"], json!(null));
}

#[tokio::test]
async fn the_retired_inbox_reports_only_the_requested_budgets_receipts() {
    use fgbudget_orm::receipt;
    use sea_orm::{ActiveModelTrait, Set};

    let app = TestApp::new().await;
    let token = household(&app).await;
    app.uploaded(&token, SHARED).await;
    for (offset, budget, state) in [
        (0, HOME, "waiting"),
        (1, HOME, "matched"),
        (2, SHARED, "waiting"),
    ] {
        let at = chrono::DateTime::from_timestamp(1_780_000_000 + offset, 0).unwrap();
        receipt::ActiveModel {
            id: Set(format!("archive-{offset}")),
            file_id: Set(budget.into()),
            object_key: Set(format!("receipts/{offset}")),
            state: Set(state.into()),
            received_at: Set(at),
            updated_at: Set(at),
            ..Default::default()
        }
        .insert(&app.db)
        .await
        .unwrap();
    }
    for (budget, count, latest) in [(HOME, 2, 1_780_000_001), (SHARED, 1, 1_780_000_002)] {
        let archived = app
            .api_get(&format!("/receipt-inbox?budget={budget}"), &token)
            .await;
        assert_eq!(
            archived,
            json!({"enabled": false, "address": null, "received_count": count,
            "waiting_count": 1, "last_received_at": latest})
        );
    }
}

#[tokio::test]
async fn bridge_features_that_are_off_read_calmly_and_refuse_to_act() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let zero = json!({"total": 0, "categorize": 0, "receipts": 0, "duplicates": 0});
    let off = json!({"worker": false, "bank_sync": false, "categorizer": false,
                     "auto_apply": false, "receipts": false, "backups": false,
                     "tracing": false, "rum": false, "proposals": false,
                     "recurring": false, "mail": false, "reference": false, "mcp": false, "assistant": false});
    let token_body = json!({ "setup_token": "aW52ZW50ZWQ=" });
    let link = json!({"account_id": "checking", "external_name": "Everyday Checking"});
    let categorize = json!({"action": "categorize", "category_id": "food", "always": false});

    // Twice: a server built without the services, then one with every switch off.
    for round in 0..2 {
        let label = format!("round {round}");
        if round == 1 {
            app.set_bridge(worker(&app, false, None));
        }
        let listed = app.api_get("/bank-connections", &token).await;
        assert_eq!(
            listed,
            json!({"enabled": false, "connections": []}),
            "{label}"
        );
        let offered = app.api_get("/bank-connections/any/accounts", &token).await;
        assert_eq!(
            offered,
            json!({"enabled": false, "accounts": [], "waiting": false, "retry_after_secs": null}),
            "{label}"
        );
        let inbox = app.api_get("/inbox", &token).await;
        let empty = json!({"enabled": false, "counts": zero, "items": []});
        assert_eq!(inbox, empty, "{label}");
        assert_eq!(app.api_get("/inbox/counts", &token).await, zero, "{label}");
        let receipts = app.api_get("/receipt-inbox", &token).await;
        let none = json!({"enabled": false, "address": null, "received_count": 0,
                          "waiting_count": 0, "last_received_at": null});
        assert_eq!(receipts, none, "{label}");
        let state = app.api_get("/categorizer", &token).await;
        assert_eq!(
            (&state["enabled"], &state["model"]),
            (&json!(false), &json!(null))
        );
        assert_eq!(state["auto_apply"], false, "{label}");
        let about = app.api(Method::GET, "/about", None, None).await;
        assert_eq!(about.json()["data"]["features"], off, "{label}");

        let acting = [
            (Method::POST, "/bank-connections", Some(token_body.clone())),
            (Method::POST, "/bank-connections/sync", None),
            (
                Method::POST,
                "/bank-connections/any/reconnect",
                Some(token_body.clone()),
            ),
            (Method::DELETE, "/bank-connections/any", None),
            (
                Method::PUT,
                "/bank-connections/any/links/ACT-1",
                Some(link.clone()),
            ),
            (Method::DELETE, "/bank-connections/any/links/ACT-1", None),
        ];
        for (method, path, data) in acting {
            let code = app
                .api_refused(method.clone(), path, &token, data, CONFLICT)
                .await;
            assert_eq!(code, "feature-disabled", "{label}: {method} {path}");
        }
        let answers = [
            ("/inbox/any/resolution", categorize.clone()),
            ("/inbox/accept", json!({"ids": ["any"]})),
        ];
        for (path, data) in answers {
            let reply = app.api(Method::POST, path, Some(&token), Some(data)).await;
            match round {
                // No inbox at all: the answer has nowhere to go.
                0 => {
                    assert_eq!(reply.status, CONFLICT, "{label}: {path}");
                    assert!(reply.body.contains("feature-disabled"), "{}", reply.body);
                }
                // An inbox that nothing fills still answers: there is just no such item.
                _ => assert!(
                    reply.status == MISSING || reply.status == StatusCode::OK,
                    "{label}: {path}: {}",
                    reply.body
                ),
            }
        }
    }
}

#[tokio::test]
async fn bridge_only_the_owner_or_an_admin_manages_a_bank_and_a_read_only_key_cannot_act() {
    let mut app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, SHARED).await;
    let cy_id = app.user_id(&cy).await;
    grant_file_access(&app.db, SHARED, &cy_id).await.unwrap();
    let bank = FakeBank::start().await;
    app.set_bridge(worker(&app, true, None));
    let scoped = |path: &str| format!("{path}?budget={SHARED}");
    let checking = {
        let data = json!({
            "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
        });
        id(&app.api_made(&scoped("/accounts"), &bo, data).await)
    };
    let token_body = || json!({ "setup_token": bank.token() });
    let link = json!({"account_id": checking, "external_name": "Everyday Checking"});

    // Cy shares the budget and may write to it, but its banks are not hers to manage.
    let code = app
        .api_refused(
            Method::POST,
            &scoped("/bank-connections"),
            &cy,
            Some(token_body()),
            DENIED,
        )
        .await;
    assert_eq!(code, "unauthorized");
    assert!(bank.queries().is_empty());
    let connection = id(&app
        .api_made(&scoped("/bank-connections"), &bo, token_body())
        .await);
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "88.00",
        Vec::new(),
    )]);
    let one = format!("/bank-connections/{connection}");
    let range = json!({ "from": day(7), "to": day(0) });
    let managing = [
        (Method::POST, format!("{one}/reconnect"), Some(token_body())),
        (
            Method::POST,
            format!("{one}/sync-range"),
            Some(range.clone()),
        ),
        (Method::POST, format!("{one}/export-range"), Some(range)),
        (Method::GET, format!("{one}/accounts"), None),
        (
            Method::PUT,
            format!("{one}/links/ACT-1"),
            Some(link.clone()),
        ),
        (Method::DELETE, format!("{one}/links/ACT-1"), None),
        (Method::DELETE, one.clone(), None),
    ];
    for (method, path, data) in &managing {
        let label = format!("{method} {path}");
        let reply = app
            .api(method.clone(), &scoped(path), Some(&cy), data.clone())
            .await;
        assert_eq!(reply.status, DENIED, "{label}: {}", reply.body);
    }
    // She sees the connection and may ask for a sync, like any writer.
    let listed = app.api_get(&scoped("/bank-connections"), &cy).await;
    assert_eq!(listed["connections"][0]["id"], connection);
    app.api_ok(Method::POST, &scoped("/bank-connections/sync"), &cy, None)
        .await;

    // A key that only reads acts on nothing, its owner's banks included.
    let reader = app.key(&bo, true).await;
    let acting = [
        (
            Method::POST,
            "/bank-connections".to_owned(),
            Some(token_body()),
        ),
        (Method::POST, "/bank-connections/sync".to_owned(), None),
        (
            Method::PUT,
            format!("{one}/links/ACT-1"),
            Some(link.clone()),
        ),
        (Method::DELETE, one.clone(), None),
        (
            Method::POST,
            "/inbox/accept".to_owned(),
            Some(json!({"ids": []})),
        ),
        (
            Method::POST,
            "/inbox/any/resolution".to_owned(),
            Some(json!({"action": "keep_both"})),
        ),
    ];
    for (method, path, data) in acting {
        let label = format!("{method} {path}");
        let reply = app.api(method, &scoped(&path), Some(&reader), data).await;
        assert_eq!(reply.status, DENIED, "{label}: {}", reply.body);
    }
    for path in [
        "/bank-connections",
        "/inbox",
        "/inbox/counts",
        "/receipt-inbox",
    ] {
        app.api_get(&scoped(path), &reader).await;
    }
    app.api_get("/categorizer", &reader).await;

    // The owner links; an admin who is not the owner may disconnect.
    let path = scoped(&format!("{one}/links/ACT-1"));
    app.api_ok(Method::PUT, &path, &bo, Some(link.clone()))
        .await;
    let other = scoped("/bank-connections/no-such-connection/links/ACT-1");
    app.api_refused(Method::PUT, &other, &bo, Some(link), MISSING)
        .await;
    app.api_ok(Method::DELETE, &scoped(&one), &ada, None).await;
    let listed = app.api_get(&scoped("/bank-connections"), &bo).await;
    assert_eq!(listed["connections"], json!([]));
}

#[tokio::test]
async fn bridge_a_setup_token_is_never_logged_or_answered_back() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bank = FakeBank::start().await;
    app.set_bridge(worker(&app, true, None));
    let (captured, guard) = capture();

    let setup = bank.token();
    let mut bodies = Vec::new();
    let data = json!({ "setup_token": setup });
    let made = app
        .api(
            Method::POST,
            "/bank-connections",
            Some(&token),
            Some(data.clone()),
        )
        .await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    let connection = id(&made.json()["data"]);
    bodies.push(made.body);
    // The same token again is the same request again: it answers with the connection made.
    let used = app
        .api(
            Method::POST,
            "/bank-connections",
            Some(&token),
            Some(data.clone()),
        )
        .await;
    assert_eq!(used.status, StatusCode::CREATED, "{}", used.body);
    assert_eq!(id(&used.json()["data"]), connection);
    assert_eq!(bank.claims(), 1);
    bodies.push(used.body);
    let path = format!("/bank-connections/{connection}/reconnect");
    // A reconnect needs a token of its own: the one the connection was made with is spent.
    let again = app.api(Method::POST, &path, Some(&token), Some(data)).await;
    assert_eq!(again.status, BAD, "{}", again.body);
    assert!(
        again.body.contains("refused the setup token"),
        "{}",
        again.body
    );
    bodies.push(again.body);
    bank.renew_token();
    let renewal = bank.token();
    let data = json!({ "setup_token": renewal });
    let renewed = app.api(Method::POST, &path, Some(&token), Some(data)).await;
    assert_eq!(renewed.status, StatusCode::OK, "{}", renewed.body);
    bodies.push(renewed.body);
    // Text that is no token at all, and a body with a field too many.
    let scribble = "not-a-token-zq81-invented";
    for data in [
        json!({ "setup_token": scribble }),
        json!({ "setup_token": scribble, "note": scribble }),
        json!({ "setup_token": "" }),
    ] {
        let reply = app
            .api(Method::POST, "/bank-connections", Some(&token), Some(data))
            .await;
        assert_eq!(reply.status, BAD, "{}", reply.body);
        bodies.push(reply.body);
    }
    drop(guard);

    let lines = captured.lines();
    let all = lines.join("\n");
    assert!(all.contains("bank connection linked"), "{all}");
    assert!(all.contains("/bank-connections"), "{all}");
    // The claim URL is what the token says once decoded: as secret as the token.
    let secrets = [
        setup.as_str(),
        renewal.as_str(),
        "/claim/demo",
        scribble,
        "invented-pass",
    ];
    for secret in secrets {
        assert!(!all.contains(secret), "a log line holds {secret}");
        for body in &bodies {
            assert!(!body.contains(secret), "an answer holds {secret}: {body}");
        }
    }
}
