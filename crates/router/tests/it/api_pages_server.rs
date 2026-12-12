//! The server's own lists and the bridge's read by cursor through the real router: notices,
//! the log, API keys, the inbox, bank connections and the accounts a bank offers. Every
//! bank, shop and amount is invented.

use std::sync::Arc;

use crate::support::api::{HOME, household, keys};
use crate::support::bridge::worker;
use crate::support::pages::{column, items_of, next_of};
use crate::support::{TestApp, three_users};
use axum::http::{Method, StatusCode};
use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_bridge_fixtures::{FakeBank, bank_account};
use fgbudget_handlers::Observe;
use fgbudget_inbox::{DuplicatePair, ReceiptFacts, ReceiptLineFacts};
use fgbudget_logging::LogBuffer;
use fgbudget_notices::{Notice, Source, codes, try_report};
use fgbudget_orm::notice;
use sea_orm::{ActiveModelTrait, ActiveValue::Set};
use serde_json::{Value, json};

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn whole(app: &TestApp, token: &str, path: &str) -> Vec<Value> {
    app.api_get(path, token).await.as_array().unwrap().clone()
}

#[tokio::test]
async fn pages_of_notices_come_to_the_whole_feed_and_ties_go_by_the_higher_id() {
    let app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    let failures = [
        codes::WORKER_PASS_FAILED,
        codes::INBOX_REFRESH_FAILED,
        codes::RECORD_PRUNE_FAILED,
        codes::BACKUP_FAILED,
        codes::DECLARED_INVALID,
    ];
    let mut made = Vec::new();
    for code in failures {
        let failure = Notice::warning(Source::Worker, code, "An invented failure");
        made.push(try_report(&app.db, failure).await.unwrap().id);
    }
    let listed = whole(&app, &ada, "/notices").await;
    let (paged, pages) = app.pages("/notices/page", &ada, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));
    assert_eq!(paged.len(), 5);
    assert!(app.pages("/notices/page", &bo, 2).await.0.is_empty());

    // Every notice seen at one moment: the id alone orders them, highest first.
    let moment = Utc::now() - TimeDelta::hours(1);
    for id in &made {
        let seen = notice::ActiveModel {
            id: Set(*id),
            last_seen_at: Set(moment),
            ..Default::default()
        };
        seen.update(&app.db).await.unwrap();
    }
    let (tied, pages) = app.pages("/notices/page", &ada, 1).await;
    let newest_first: Vec<String> = made.iter().rev().map(i64::to_string).collect();
    assert_eq!((column(&tied, "id"), pages), (newest_first.clone(), 5));

    // A notice filed between two reads goes to the top, behind the cursor: the walk goes on.
    let first = app.api_get("/notices/page?size=2", &ada).await;
    let fresh = Notice::error(
        Source::Sync,
        codes::LIVE_COPY_REBUILT,
        "An invented rebuild",
    );
    try_report(&app.db, fresh).await.unwrap();
    let (rest, _) = app
        .pages_from("/notices/page", &ada, 2, next_of(&first))
        .await;
    assert_eq!(column(&rest, "id"), newest_first[2..]);

    let read = format!("/notices/{}/read", made[0]);
    app.api_ok(Method::POST, &read, &ada, None).await;
    let (unread, _) = app.pages("/notices/page?unread=true", &ada, 2).await;
    assert_eq!(unread.len(), 5);
    let (errors, _) = app.pages("/notices/page?severity=error", &ada, 2).await;
    assert_eq!(column(&errors, "code"), [codes::LIVE_COPY_REBUILT]);
    app.ensure_page_checks("/notices/page", &ada, 501).await;
    let bad = StatusCode::BAD_REQUEST;
    for never_given in ["/notices/page?after=1~x7", "/notices/page?after=0~7"] {
        app.api_refused(Method::GET, never_given, &ada, None, bad)
            .await;
    }
}

#[tokio::test]
async fn pages_of_the_log_come_to_the_whole_log_newest_first_for_admins_only() {
    let mut app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    let logs = Arc::new(LogBuffer::new(1_000, 1024 * 1024));
    app.set_observe(Observe {
        logs: logs.clone(),
        ..Observe::default()
    });
    let _capture = fgbudget_logging::capture(logs.clone());
    for attempt in 1..=5 {
        tracing::warn!(target: "fgbudget_invented", attempt, "an invented warning");
    }
    let path = "/logs/page?target=fgbudget_invented";
    let listed = whole(&app, &ada, "/logs?target=fgbudget_invented").await;
    let (paged, pages) = app.pages(path, &ada, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));
    let attempts: Vec<i64> = paged
        .iter()
        .map(|entry| entry["fields"]["attempt"].as_i64().unwrap())
        .collect();
    assert_eq!(attempts, [5, 4, 3, 2, 1]);

    // Lines written between two reads are newer than the cursor: none is read twice.
    let first = app.api_get(&format!("{path}&size=2"), &ada).await;
    tracing::warn!(target: "fgbudget_invented", attempt = 6, "an invented warning");
    tracing::warn!(target: "fgbudget_invented", attempt = 7, "an invented warning");
    let (rest, _) = app.pages_from(path, &ada, 2, next_of(&first)).await;
    assert_eq!(column(&rest, "seq"), column(&listed[2..], "seq"));
    let (loud, _) = app
        .pages("/logs/page?level=error&target=fgbudget_invented", &ada, 2)
        .await;
    assert!(loud.is_empty());

    let denied = StatusCode::FORBIDDEN;
    let code = app.api_refused(Method::GET, "/logs/page", &bo, None, denied);
    assert_eq!(code.await, "unauthorized");
    app.ensure_page_checks("/logs/page", &ada, 501).await;
    let bad = StatusCode::BAD_REQUEST;
    app.api_refused(Method::GET, "/logs/page?after=0~x7", &ada, None, bad)
        .await;
}

#[tokio::test]
async fn pages_of_api_keys_come_to_a_persons_own_keys_newest_first() {
    let app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    for _ in 0..5 {
        app.key(&ada, true).await;
    }
    app.key(&bo, false).await;
    let listed = whole(&app, &ada, "/api-keys?size=50").await;
    let (paged, pages) = app.pages("/api-keys/page", &ada, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));
    let ids: Vec<i64> = paged
        .iter()
        .map(|key| key["id"].as_i64().unwrap())
        .collect();
    assert!(ids.windows(2).all(|pair| pair[0] > pair[1]), "{ids:?}");
    assert_eq!(app.pages("/api-keys/page", &bo, 2).await.0.len(), 1);

    // A key made or revoked between two reads leaves the rest of the walk as it was.
    let first = app.api_get("/api-keys/page?size=2", &ada).await;
    app.key(&ada, true).await;
    let revoked = format!("/api-keys/{}", ids[1]);
    app.api_ok(Method::DELETE, &revoked, &ada, None).await;
    let (rest, _) = app
        .pages_from("/api-keys/page", &ada, 2, next_of(&first))
        .await;
    assert_eq!(column(&rest, "id"), column(&listed[2..], "id"));
    app.ensure_page_checks("/api-keys/page", &ada, 501).await;
    let bad = StatusCode::BAD_REQUEST;
    app.api_refused(Method::GET, "/api-keys/page?after=0~x7", &ada, None, bad)
        .await;
}

async fn charge(app: &TestApp, token: &str, account: &str, payee: &str) -> String {
    let data = json!({
        "date": Utc::now().date_naive().to_string(), "account_id": account,
        "payee_name": payee, "category_id": null, "amount": -1234, "notes": "",
        "cleared": false, "transfer_account_id": null, "splits": [],
    });
    id(&app.api_made("/transactions", token, data).await)
}

fn receipt(number: usize, merchant: &str) -> ReceiptFacts {
    ReceiptFacts {
        receipt_id: format!("receipt-{number}"),
        merchant: merchant.to_owned(),
        reference: None,
        lines: vec![ReceiptLineFacts {
            description: "Oat milk".to_owned(),
            amount: 1234,
        }],
        total: 1234,
    }
}

#[tokio::test]
async fn pages_of_the_inbox_come_to_the_whole_inbox_and_ties_go_by_id() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let empty = app.api_get("/inbox/page", &token).await;
    assert_eq!(empty, json!({"items": [], "next": null}));
    let bridge = worker(&app, false, None);
    app.set_bridge(bridge.clone());
    let inbox = bridge.inbox();
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let checking = id(&app.api_made("/accounts", &token, data).await);

    // Five receipts opened at one moment, so only the id orders them.
    let moment: DateTime<Utc> = Utc::now() - TimeDelta::hours(1);
    let shops = [
        "Fernhill Market",
        "Lantern Cafe",
        "Pelican Grocery",
        "Alder Bakery",
        "Quay Books",
    ];
    for (number, shop) in shops.into_iter().enumerate() {
        let charged = charge(&app, &token, &checking, shop).await;
        let opened = inbox.open_receipt(HOME, &charged, receipt(number, shop), moment);
        assert!(opened.await.unwrap());
    }
    let listed = items_of(&app.api_get("/inbox", &token).await);
    let (paged, pages) = app.pages("/inbox/page", &token, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));
    let mut by_id = column(&paged, "id");
    by_id.sort();
    assert_eq!(column(&paged, "id"), by_id);
    assert_eq!(keys(&paged[0]), ["id", "kind", "receipt", "transaction"]);

    // Between two reads: a newer item, an older one, and the cursor's own item answered.
    let first = app.api_get("/inbox/page?size=2", &token).await;
    let newer = charge(&app, &token, &checking, "Tidewater Gym").await;
    let opened = inbox.open_receipt(HOME, &newer, receipt(8, "Tidewater Gym"), Utc::now());
    assert!(opened.await.unwrap());
    let older = charge(&app, &token, &checking, "Juniper Florist").await;
    let before = moment - TimeDelta::hours(1);
    let opened = inbox.open_receipt(HOME, &older, receipt(9, "Juniper Florist"), before);
    assert!(opened.await.unwrap());
    let answered = format!("/inbox/{}/resolution", id(&items_of(&first)[1]));
    let reject = json!({"action": "reject_receipt"});
    app.api_ok(Method::POST, &answered, &token, Some(reject))
        .await;
    let (rest, _) = app
        .pages_from("/inbox/page", &token, 2, next_of(&first))
        .await;
    let mut wanted = column(&listed[2..], "id");
    let rest_ids = column(&rest, "id");
    assert_eq!(rest_ids[..3], wanted[..]);
    assert_eq!(rest[3]["transaction"]["id"], older);
    wanted.push(rest_ids[3].clone());
    assert_eq!(rest_ids, wanted);

    let pair = DuplicatePair {
        bank_transaction: charge(&app, &token, &checking, "Harbor Vet").await,
        entered_transaction: charge(&app, &token, &checking, "Harbor Vet").await,
        is_transfer: false,
    };
    let entered = pair.entered_transaction.clone();
    let opened = inbox.open_duplicates(HOME, &[pair], Utc::now()).await;
    assert_eq!(opened.unwrap(), 1);
    let (doubles, _) = app.pages("/inbox/page?kind=duplicate", &token, 2).await;
    assert_eq!(column(&doubles, "kind"), ["duplicate"]);
    assert_eq!(doubles[0]["other"]["id"], entered);
    let (receipts, pages) = app.pages("/inbox/page?kind=receipt", &token, 4).await;
    assert_eq!((receipts.len(), pages), (6, 2));
    let bad = StatusCode::BAD_REQUEST;
    app.api_refused(Method::GET, "/inbox/page?after=1~xab", &token, None, bad)
        .await;
}

#[tokio::test]
async fn pages_of_banks_and_the_accounts_one_offers_come_to_the_whole_lists() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let bank = FakeBank::start().await;
    app.set_bridge(worker(&app, true, None));
    let mut made = Vec::new();
    for _ in 0..3 {
        let data = json!({ "setup_token": bank.token() });
        made.push(app.api_made("/bank-connections", &token, data).await);
        bank.renew_token();
    }
    let listed = app.api_get("/bank-connections", &token).await;
    let (paged, pages) = app.pages("/bank-connections/page", &token, 2).await;
    assert_eq!((&json!(paged), pages), (&listed["connections"], 2));
    assert_eq!(paged.len(), 3);

    // A bank linked between two reads is the newest, so it ends the walk.
    let first = app.api_get("/bank-connections/page?size=2", &token).await;
    let data = json!({ "setup_token": bank.token() });
    let fourth = app.api_made("/bank-connections", &token, data).await;
    let rest = app.pages_from("/bank-connections/page", &token, 2, next_of(&first));
    assert_eq!(rest.await.0, [paged[2].clone(), fourth]);

    bank.set_accounts(vec![
        bank_account("ACT-5", "Travel", "5.00", vec![]),
        bank_account("ACT-4", "savings", "4.00", vec![]),
        bank_account("ACT-3", "Everyday Checking", "3.00", vec![]),
        bank_account("ACT-2", "Savings", "2.00", vec![]),
        bank_account("ACT-1", "SAVINGS", "1.00", vec![]),
    ]);
    let asked = bank.queries().len();
    let connection = id(&made[0]);
    let path = format!("/bank-connections/{connection}/accounts/page");
    let page = app.api_get(&format!("{path}?size=2"), &token).await;
    assert_eq!(
        keys(&page),
        ["enabled", "items", "next", "retry_after_secs", "waiting"]
    );
    assert_eq!(
        (&page["enabled"], &page["waiting"]),
        (&json!(true), &json!(false))
    );
    let (offered, pages) = app.pages(&path, &token, 2).await;
    // By name without regard to case; the bank's id orders the three of one name.
    let wanted = ["ACT-3", "ACT-1", "ACT-2", "ACT-4", "ACT-5"];
    assert_eq!(
        (column(&offered, "external_id"), pages),
        (wanted.map(String::from).to_vec(), 3)
    );
    let whole = format!("/bank-connections/{connection}/accounts");
    let whole = app.api_get(&whole, &token).await;
    assert_eq!(whole["accounts"].as_array().unwrap().len(), 5);
    let reads = bank.queries().len() - asked;
    assert_eq!(reads, 1, "every page was cut from one read of the bank");
    app.ensure_page_checks(&path, &token, 501).await;
    let missing = "/bank-connections/no-such-bank/accounts/page";
    let gone = StatusCode::NOT_FOUND;
    app.api_refused(Method::GET, missing, &token, None, gone)
        .await;
}
