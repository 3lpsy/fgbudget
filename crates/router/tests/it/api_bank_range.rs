//! Sync range and Export range through the real router, against the loopback fake of the
//! bank bridge. Every bank, payee and amount is invented.

use crate::support::TestApp;
use crate::support::api::{household, keys};
use crate::support::bridge::{capture, worker};
use axum::http::{Method, StatusCode};
use chrono::{TimeDelta, Utc};
use fgbudget_bridge_fixtures::{FakeBank, bank_account, bank_transaction};
use fgbudget_queries::reserve_bank_requests;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
/// The default `max_daily_requests` of the worker the tests build.
const LIMIT: u32 = 20;

fn day(back: i64) -> String {
    let at = Utc::now() - TimeDelta::days(back);
    at.date_naive().format("%Y-%m-%d").to_string()
}

fn checking(transactions: Vec<Value>) -> Vec<Value> {
    let account = bank_account("ACT-1", "Everyday Checking", "88.00", transactions);
    vec![account]
}

fn two_rows() -> Vec<Value> {
    vec![
        bank_transaction("T-1", &day(3), "-12.34", "Pelican Grocery"),
        bank_transaction("T-2", &day(1), "-5.00", "Lantern Coffee"),
    ]
}

/// A household with one bank connection whose one account feeds a new budget account from
/// a week back. Returns the session, the connection's path and the budget account.
async fn linked(app: &mut TestApp, bank: &FakeBank) -> (String, String, String) {
    let token = household(app).await;
    app.set_bridge(worker(app, true, None));
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let account = app.api_made("/accounts", &token, data).await;
    let account = account["id"].as_str().unwrap().to_owned();
    let data = json!({ "setup_token": bank.token() });
    let made = app.api_made("/bank-connections", &token, data).await;
    let one = format!("/bank-connections/{}", made["id"].as_str().unwrap());
    bank.set_accounts(checking(Vec::new()));
    let link = json!({
        "account_id": account, "external_name": "Everyday Checking", "sync_start": day(7),
    });
    let path = format!("{one}/links/ACT-1");
    app.api_ok(Method::PUT, &path, &token, Some(link)).await;
    (token, one, account)
}

fn week() -> Value {
    json!({ "from": day(7), "to": day(0) })
}

async fn row_count(app: &TestApp, token: &str) -> usize {
    let page = app.api_get("/transactions?size=500", token).await;
    page["items"].as_array().unwrap().len()
}

#[tokio::test]
async fn bank_range_export_reads_and_sync_imports_only_what_is_missing() {
    let mut app = TestApp::new().await;
    let bank = FakeBank::start().await;
    let (token, one, account) = linked(&mut app, &bank).await;
    bank.set_accounts(checking(two_rows()));
    let sync_path = format!("{one}/sync-range");
    let export_path = format!("{one}/export-range");

    // An export answers the bridge's rows and brings none of them into the budget.
    let export = app
        .api_ok(Method::POST, &export_path, &token, Some(week()))
        .await;
    let shape = [
        "accounts",
        "csv",
        "file_name",
        "from",
        "include_pending",
        "notices",
        "to",
    ];
    assert_eq!(keys(&export), shape);
    let name = format!("simplefin-{}-to-{}.csv", day(7), day(0));
    assert_eq!(export["file_name"], name.as_str());
    // The server's own setting when the request names none: pending rows are asked for.
    assert_eq!(export["include_pending"], true);
    let returned = json!({
        "account_id": account, "reported": true, "posted": 2, "pending": 0,
        "oldest": day(3), "newest": day(1),
    });
    assert_eq!(export["accounts"], json!([returned]));
    let csv = export["csv"].as_str().unwrap();
    assert_eq!(csv.lines().count(), 3, "{csv}");
    assert!(
        csv.starts_with("account_id,account_name,institution,"),
        "{csv}"
    );
    assert!(
        csv.contains("ACT-1,Everyday Checking,Harbor Credit Union,"),
        "{csv}"
    );
    assert_eq!(row_count(&app, &token).await, 0);

    let (captured, guard) = capture();
    let first = app
        .api_ok(Method::POST, &sync_path, &token, Some(week()))
        .await;
    drop(guard);
    let shape = [
        "accounts",
        "duplicates",
        "from",
        "notices",
        "to",
        "transfers",
    ];
    assert_eq!(keys(&first), shape);
    let result = &first["accounts"][0];
    let shape = [
        "added",
        "imported",
        "returned",
        "skipped",
        "skipped_reasons",
        "unchanged",
        "updated",
    ];
    assert_eq!(keys(result), shape);
    assert_eq!(
        (&result["added"], &result["imported"]),
        (&json!(2), &json!(true))
    );
    assert_eq!(result["returned"], returned);
    assert_eq!(row_count(&app, &token).await, 2);

    // The read and the import each leave a line, with ids, days and counts and no row.
    let lines = captured.lines().join("\n");
    assert!(lines.contains("bank bridge answered"), "{lines}");
    assert!(lines.contains("read=\"sync_range\""), "{lines}");
    assert!(lines.contains("rows_posted=2"), "{lines}");
    assert!(lines.contains("bank range sync finished"), "{lines}");
    assert!(lines.contains(&format!("{account}:2/0/0/0")), "{lines}");
    for told in [
        "Pelican",
        "PELICAN",
        "Lantern",
        "-12.34",
        "ACT-1",
        "invented-pass",
    ] {
        assert!(!lines.contains(told), "the log says {told}: {lines}");
    }

    // A row the bank dated between the two: the range read again adds it alone.
    let mut reported = two_rows();
    reported.push(bank_transaction("T-3", &day(2), "-7.00", "Heron Hardware"));
    bank.set_accounts(checking(reported));
    let again = app
        .api_ok(Method::POST, &sync_path, &token, Some(week()))
        .await;
    let result = &again["accounts"][0];
    assert_eq!(
        (&result["added"], &result["unchanged"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(result["returned"]["posted"], 3);
    assert_eq!(row_count(&app, &token).await, 3);

    // The connection's own sync has still never run, and three reads were counted.
    let listed = app.api_get("/bank-connections", &token).await;
    let connection = &listed["connections"][0];
    assert_eq!(connection["last_sync_at"], json!(null));
    assert_eq!(connection["requests_used"], 4, "the claim and three reads");
}

#[tokio::test]
async fn bank_range_imports_a_hold_as_the_server_does_and_only_an_export_names_pending() {
    let mut app = TestApp::new().await;
    let bank = FakeBank::start().await;
    let (token, one, _account) = linked(&mut app, &bank).await;
    let noon = |back: i64| (Utc::now() - TimeDelta::days(back)).timestamp();
    let hold = json!({
        "id": "T-9", "posted": 0, "transacted_at": noon(1), "amount": "-3.00",
        "description": "HOLD", "pending": true,
    });
    let mut reported = two_rows();
    reported.push(hold);
    bank.set_accounts(checking(reported));

    let synced = app
        .api_ok(
            Method::POST,
            &format!("{one}/sync-range"),
            &token,
            Some(week()),
        )
        .await;
    let result = &synced["accounts"][0];
    // The hold is imported, uncleared: nothing is left out for being pending.
    assert_eq!(
        (&result["added"], &result["skipped"]),
        (&json!(3), &json!(0))
    );
    assert_eq!(result["skipped_reasons"], json!([]));
    assert_eq!(result["returned"]["pending"], 1);
    assert!(bank.queries().pop().unwrap().contains("pending=1"));

    // A sync takes the server's setting only; an export may ask for pending rows itself.
    let mut asked = week();
    asked["include_pending"] = json!(true);
    let path = format!("{one}/sync-range");
    let refused = app.api(Method::POST, &path, Some(&token), Some(asked.clone()));
    assert_eq!(refused.await.status, BAD);
    let export = app
        .api_ok(
            Method::POST,
            &format!("{one}/export-range"),
            &token,
            Some(asked),
        )
        .await;
    assert_eq!(export["include_pending"], true);
    assert!(bank.queries().pop().unwrap().contains("pending=1"));
    assert!(
        export["csv"].as_str().unwrap().contains(",T-9,0,,"),
        "{export}"
    );
}

#[tokio::test]
async fn bank_range_refuses_bad_input_and_a_read_only_key_before_asking_the_bridge() {
    let mut app = TestApp::new().await;
    let bank = FakeBank::start().await;
    let (token, one, _account) = linked(&mut app, &bank).await;
    bank.set_accounts(checking(two_rows()));
    let before = bank.queries().len();

    let bad = [
        json!({ "from": day(1), "to": day(3) }),
        json!({ "from": "2026-3-5", "to": day(0) }),
        json!({ "from": "2026-02-30", "to": day(0) }),
        json!({ "from": day(7), "to": day(-3) }),
        json!({ "from": day(721), "to": day(0) }),
        json!({ "from": day(7), "to": day(0), "account_ids": ["not-linked"] }),
        json!({ "from": day(7), "to": day(0), "account_ids": [] }),
        json!({ "from": day(7) }),
    ];
    for tool in ["sync-range", "export-range"] {
        let path = format!("{one}/{tool}");
        for body in &bad {
            let reply = app.api(Method::POST, &path, Some(&token), Some(body.clone()));
            let reply = reply.await;
            assert_eq!(reply.status, BAD, "{tool} {body}: {}", reply.body);
        }
        // The longest range is said in days.
        let long = json!({ "from": day(721), "to": day(0) });
        let reply = app.api(Method::POST, &path, Some(&token), Some(long)).await;
        assert!(reply.body.contains("at most 720 days"), "{}", reply.body);

        let missing = format!("/bank-connections/no-such-connection/{tool}");
        let reply = app.api(Method::POST, &missing, Some(&token), Some(week()));
        assert_eq!(reply.await.status, StatusCode::NOT_FOUND, "{tool}");

        let reader = app.key(&token, true).await;
        let reply = app.api(Method::POST, &path, Some(&reader), Some(week()));
        assert_eq!(reply.await.status, StatusCode::FORBIDDEN, "{tool}");
    }
    assert_eq!(
        bank.queries().len(),
        before,
        "a refused range asked the bridge"
    );
    assert_eq!(row_count(&app, &token).await, 0);
}

#[tokio::test]
async fn bank_range_past_the_daily_limit_is_refused_with_how_long_to_wait() {
    let mut app = TestApp::new().await;
    let bank = FakeBank::start().await;
    let (token, one, _account) = linked(&mut app, &bank).await;
    bank.set_accounts(checking(two_rows()));
    let connection = one.trim_start_matches("/bank-connections/").to_owned();
    // The rest of the connection's day is spent: the claim that linked it was the first.
    let spent = reserve_bank_requests(&app.db, &connection, LIMIT - 1, LIMIT, Utc::now()).await;
    assert_eq!(spent.unwrap(), None);
    let before = bank.queries().len();

    for tool in ["sync-range", "export-range"] {
        let path = format!("{one}/{tool}");
        let reply = app
            .api(Method::POST, &path, Some(&token), Some(week()))
            .await;
        assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE, "{tool}");
        let said = "daily request limit. Try again in 1440 minutes";
        assert!(reply.body.contains(said), "{tool}: {}", reply.body);
    }
    assert_eq!(bank.queries().len(), before, "the bridge was asked");
    assert_eq!(row_count(&app, &token).await, 0);
}
