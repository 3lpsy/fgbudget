//! Every endpoint, the sync routes, a cold open and the worker's jobs on a budget of five
//! years: each is held to a number of statements, so a query per row cannot come back, and
//! to a generous time. The fixture is built through `/sync/sync`, as a client would fill it.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::support::api::HOME;
use crate::support::bridge::worker;
use crate::support::budget::{NODE_B, envelope};
use crate::support::large::{self, Log};
use crate::support::limits::LIMITS;
use crate::support::measure::{Limit, Report, longest_stall};
use crate::support::proposals::on;
use crate::support::{TestApp, ada};
use crate::support::{perf_assistant, perf_mcp, perf_recurring, recurring};
use axum::http::Method;
use chrono::{Datelike, Months, TimeDelta, Utc};
use fgbudget_bridge_fixtures::{FakeBank, bank_account, bank_transaction};
use fgbudget_file_store::FileId;
use fgbudget_handlers::Observe;
use fgbudget_log_store::LogStore;
use fgbudget_logging::{Level, LogEntry};
use fgbudget_orm::{inbox_item, notice};
use fgbudget_sync_proto::{MessageEnvelope, SyncRequest};
use sea_orm::{ActiveValue::Set, EntityTrait};
use serde_json::{Value, json};

/// Set on a measuring branch only: fails the test at its end so CI keeps the printed table.
const KEEP_REPORT: bool = false;

const BATCH: usize = 20_000;
/// The longest a packed download may hold the test's thread: decoding and hashing the whole
/// log there held it for seconds.
const MOST_PACKING_STALL: Duration = Duration::from_millis(500);
/// Later than any message: a sync that asks for nothing back.
const NOTHING_NEWER: &str = "2999-01-01T00:00:00.000Z-0000-0000000000000000";

fn sync_request(group: &str, messages: Vec<MessageEnvelope>, since: &str) -> SyncRequest {
    SyncRequest {
        messages,
        file_id: HOME.to_owned(),
        group_id: group.to_owned(),
        key_id: String::new(),
        since: since.to_owned(),
    }
}

/// Fills the budget batch by batch. The last two are measured, a full one and the rest: by
/// then the log is near its full size.
async fn fill(app: &TestApp, report: &mut Report, token: &str, group: &str, log: &Log) {
    let batches: Vec<&[MessageEnvelope]> = log.messages.chunks(BATCH).collect();
    let last = batches.len() - 1;
    let batches_len = batches.len();
    for (index, batch) in batches.into_iter().enumerate() {
        let request = sync_request(group, batch.to_vec(), NOTHING_NEWER);
        if index == last || index + 2 == batches_len {
            let name = format!("POST /sync/sync, {} new messages", batch.len());
            report.time(&name, None, app.synced(token, &request)).await;
        } else {
            app.synced(token, &request).await;
        }
    }
}

/// What the server database holds beside a long-lived budget: answered and waiting inbox
/// items and notices.
async fn seed_server_rows(app: &TestApp, log: &Log) {
    let now = Utc::now();
    let mut items = Vec::new();
    let suggestion = r#"{"suggestion":{"category_id":"cat-3-1","confidence":85,"reason":"history"},"is_settled":true}"#;
    for (index, transaction) in log.uncategorized.iter().enumerate() {
        items.push((
            "categorize",
            transaction.clone(),
            String::new(),
            suggestion,
            "open",
            index,
        ));
    }
    for index in 0..200 {
        let (bank, entered) = (format!("tx-{:05}", index * 20 + 2), index * 20 + 3);
        let entered = format!("tx-{entered:05}");
        items.push(("duplicate", bank, entered, "{}", "open", index));
    }
    for index in 0..2_500 {
        let transaction = format!("tx-{:05}", index * 3 + 4);
        let other = "answered".to_owned();
        items.push(("categorize", transaction, other, "{}", "resolved", index));
    }
    let rows = items.into_iter().enumerate().map(
        |(number, (kind, transaction, other, payload, state, index))| inbox_item::ActiveModel {
            id: Set(format!("inbox-{number}")),
            file_id: Set(HOME.to_owned()),
            kind: Set(kind.to_owned()),
            transaction_id: Set(transaction),
            other_id: Set(other),
            payload: Set(payload.to_owned()),
            state: Set(state.to_owned()),
            resolution: Set((state == "resolved").then(|| "categorize".to_owned())),
            created_at: Set(now - TimeDelta::minutes(index as i64)),
            resolved_at: Set((state == "resolved").then_some(now)),
        },
    );
    let rows: Vec<_> = rows.collect();
    for chunk in rows.chunks(500) {
        let insert = inbox_item::Entity::insert_many(chunk.to_vec());
        insert.exec_without_returning(&app.db).await.unwrap();
    }
    let notices: Vec<_> = (0..3_000_i64)
        .map(|index| notice::ActiveModel {
            created_at: Set(now - TimeDelta::minutes(index)),
            last_seen_at: Set(now - TimeDelta::minutes(index / 2)),
            severity: Set(["error", "warning", "info"][index as usize % 3].to_owned()),
            source: Set("bank-sync".to_owned()),
            code: Set(format!("invented-{index}")),
            message: Set("An invented failure".to_owned()),
            file_id: Set((index % 30 != 0).then(|| HOME.to_owned())),
            detail: Set(None),
            count: Set(1 + index % 4),
            read_at: Set((index % 2 == 0).then_some(now)),
            dismissed_at: Set(None),
            ..Default::default()
        })
        .collect();
    for chunk in notices.chunks(500) {
        let insert = notice::Entity::insert_many(chunk.to_vec());
        insert.exec_without_returning(&app.db).await.unwrap();
    }
}

async fn read(
    app: &TestApp,
    report: &mut Report,
    path: &str,
    token: &str,
    limit: Option<Limit>,
) -> Value {
    let name = format!("GET {path}");
    let shown = name.split("after=").next().unwrap_or(&name).to_owned();
    report.time(&shown, limit, app.api_get(path, token)).await
}

async fn write(
    app: &TestApp,
    report: &mut Report,
    (method, path, name): (Method, &str, &str),
    token: &str,
    data: Value,
) -> Value {
    let work = app.api_ok(method, path, token, Some(data));
    report.time(name, None, work).await
}

fn entry(account: &str, payee: &str, category: Value, amount: i64) -> Value {
    json!({
        "date": Utc::now().date_naive().to_string(), "account_id": account,
        "payee_name": payee, "category_id": category, "amount": amount, "notes": "",
        "cleared": false, "transfer_account_id": null, "splits": [],
    })
}

async fn reads(app: &TestApp, report: &mut Report, token: &str) {
    let today = Utc::now().date_naive();
    let month = today.format("%Y-%m").to_string();
    let earlier = (today - chrono::Months::new(23))
        .format("%Y-%m")
        .to_string();
    report.rename(month.clone(), "{month}");
    report.rename(earlier.clone(), "{earlier}");
    let first = today.with_day(1).unwrap();
    let last = first + Months::new(1) - TimeDelta::days(1);
    let path = format!("/transactions/summary?category_group_id=group-3&from={first}&to={last}");
    report
        .time(
            "GET /transactions/summary, category group this month",
            None,
            app.api_get(&path, token),
        )
        .await;
    for path in [
        "/session".to_owned(),
        "/budgets".to_owned(),
        format!("/months/{month}"),
        format!("/months/{earlier}"),
        "/category-groups".to_owned(),
        format!("/category-usage?month={month}"),
        "/accounts".to_owned(),
        "/transactions".to_owned(),
        "/transactions?size=500".to_owned(),
        "/transactions?account_id=acct-3".to_owned(),
        "/transactions?category_id=cat-3-2".to_owned(),
        "/transactions?uncategorized=true".to_owned(),
        "/transactions?search=payee%200042".to_owned(),
        "/transactions?search=84.50".to_owned(),
        "/payees".to_owned(),
        "/rules".to_owned(),
        format!("/reports/spending?from={earlier}&to={month}"),
        "/members".to_owned(),
        "/inbox".to_owned(),
        "/inbox/counts".to_owned(),
        "/notices".to_owned(),
        "/notices?size=100&unread=true".to_owned(),
        "/notices/unread-count".to_owned(),
        "/api-keys".to_owned(),
        "/bank-connections".to_owned(),
        "/categorizer".to_owned(),
        "/status".to_owned(),
        "/logs".to_owned(),
        "/payees/page".to_owned(),
        "/payees/page?size=500".to_owned(),
        "/payees/page?search=payee%200042".to_owned(),
        "/rules/page".to_owned(),
        "/rules/page?search=payee%200042".to_owned(),
        "/inbox/page".to_owned(),
        "/notices/page".to_owned(),
        "/logs/page".to_owned(),
        "/api-keys/page".to_owned(),
        "/bank-connections/page".to_owned(),
    ] {
        read(app, report, &path, token, None).await;
    }
    // Asked again with nothing changed, the sums are remembered.
    for path in [
        format!("/months/{month}"),
        format!("/category-usage?month={month}"),
        "/accounts".to_owned(),
        "/payees".to_owned(),
    ] {
        let name = format!("GET {path}, again");
        report.time(&name, None, app.api_get(&path, token)).await;
    }
    // Deep in the list a page must cost what the first one does.
    let mut next = String::new();
    for _ in 0..40 {
        let page = app
            .api_get(&format!("/transactions?size=50{next}"), token)
            .await;
        next = format!("&after={}", page["next"].as_str().unwrap());
    }
    let deep = format!("/transactions?size=50{next}");
    let page = read(app, report, &deep, token, None).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 50);
    let about = app.api(Method::GET, "/about", None, None);
    report.time("GET /about", None, about).await;
}

async fn writes(app: &TestApp, report: &mut Report, token: &str) {
    let month = Utc::now().date_naive().format("%Y-%m").to_string();
    let new = entry("acct-1", "Invented payee 0042", json!("cat-2-2"), -1_250);
    let post = (Method::POST, "/transactions", "POST /transactions");
    let made = write(app, report, post, token, new.clone()).await;
    let path = format!("/transactions/{}", made["id"].as_str().unwrap());
    let put = (Method::PUT, path.as_str(), "PUT /transactions/{id}");
    let mut edited = new.clone();
    edited["amount"] = json!(-1_300);
    write(app, report, put, token, edited).await;
    let delete = app.api_ok(Method::DELETE, &path, token, None);
    report.time("DELETE /transactions/{id}", None, delete).await;

    let mut split = entry("acct-1", "Invented payee 0043", Value::Null, -3_000);
    split["splits"] = json!([
        {"category_id": "cat-2-2", "amount": -1_000, "notes": ""},
        {"category_id": "cat-3-3", "amount": -2_000, "notes": ""},
    ]);
    let post = (Method::POST, "/transactions", "POST /transactions, a split");
    write(app, report, post, token, split).await;
    let mut transfer = entry("acct-1", "", Value::Null, -5_000);
    transfer["transfer_account_id"] = json!("acct-2");
    let post = (
        Method::POST,
        "/transactions",
        "POST /transactions, a transfer",
    );
    write(app, report, post, token, transfer).await;

    let path = format!("/months/{month}/categories/cat-2-2");
    let patch = (
        Method::PATCH,
        path.as_str(),
        "PATCH /months/{month}/categories/{id}",
    );
    write(app, report, patch, token, json!({"budgeted": 95_000})).await;
    let path = format!("/months/{month}/moves");
    let moved = json!({"from_category_id": "cat-2-2", "to_category_id": "cat-3-3", "amount": 600});
    let post = (Method::POST, path.as_str(), "POST /months/{month}/moves");
    write(app, report, post, token, moved).await;
    let post = (Method::POST, "/payees", "POST /payees");
    write(
        app,
        report,
        post,
        token,
        json!({"name": "Invented new payee"}),
    )
    .await;
    let post = (Method::POST, "/categories", "POST /categories");
    let category = json!({"group_id": "group-4", "name": "Invented new category"});
    write(app, report, post, token, category).await;
    let rule = json!({
        "match": "all",
        "conditions": [
            {"field": "payee", "op": "is", "value": "payee-7"},
            {"field": "notes", "op": "contains", "value": "invented"},
        ],
        "actions": [{"field": "category", "value": "cat-5-5"}],
    });
    let post = (Method::POST, "/rules", "POST /rules");
    write(app, report, post, token, rule).await;
    let merge = json!({"payee_ids": ["payee-11", "payee-12"]});
    let post = (
        Method::POST,
        "/payees/payee-10/merge",
        "POST /payees/{id}/merge",
    );
    write(app, report, post, token, merge).await;
    let post = (
        Method::POST,
        "/accounts/acct-7/reconciliations",
        "POST /accounts/{id}/reconciliations",
    );
    write(app, report, post, token, json!({"statement_balance": 0})).await;

    let answer = json!({"action": "categorize", "category_id": "cat-3-1", "always": false});
    let post = (
        Method::POST,
        "/inbox/inbox-0/resolution",
        "POST /inbox/{id}/resolution",
    );
    write(app, report, post, token, answer).await;
    let ids: Vec<String> = (1..51).map(|index| format!("inbox-{index}")).collect();
    let post = (
        Method::POST,
        "/inbox/accept",
        "POST /inbox/accept, 50 items",
    );
    write(app, report, post, token, json!({ "ids": ids })).await;
    let read_notice = app.api_ok(Method::POST, "/notices/5/read", token, None);
    report
        .time("POST /notices/{id}/read", None, read_notice)
        .await;
}

/// The Actual client's open sequence, including its final pull with no outgoing changes.
async fn client_open(app: &TestApp, token: &str, group: &str) -> Duration {
    let start = Instant::now();
    for path in ["/info", "/account/validate", "/sync/list-user-files"] {
        assert!(
            app.get(path, Some(token)).await.status.is_success(),
            "{path}"
        );
    }
    assert!(
        app.file_get("/sync/get-user-file-info", token, HOME)
            .await
            .status
            .is_success()
    );
    let request = sync_request(group, Vec::new(), NOTHING_NEWER);
    assert!(app.synced(token, &request).await.messages.is_empty());
    start.elapsed()
}

async fn sync_routes(app: &TestApp, report: &mut Report, token: &str, group: &str, log: &Log) {
    let at = Utc::now() - TimeDelta::hours(1);
    let fresh: Vec<MessageEnvelope> = (0..10)
        .map(|index| {
            let stamp = (at + TimeDelta::milliseconds(index)).format("%Y-%m-%dT%H:%M:%S%.3fZ");
            let stamp = format!("{stamp}-0000-{NODE_B}");
            let row = format!("tx-{:05}", 2 + index * 20);
            envelope(&stamp, "transactions", &row, "notes", "S:invented edit")
        })
        .collect();
    let request = sync_request(group, fresh, NOTHING_NEWER);
    let small = app.synced(token, &request);
    report
        .time("POST /sync/sync, 10 new messages", None, small)
        .await;
    let since = log.messages[log.messages.len() - 30_000].timestamp.clone();
    let request = sync_request(group, Vec::new(), &since);
    let behind = app.synced(token, &request);
    let name = "POST /sync/sync, a client 30,000 messages behind";
    let answer = report.time(name, None, behind).await;
    assert!(answer.messages.len() >= 29_999);
    let list = app.get("/sync/list-user-files", Some(token));
    report.time("GET /sync/list-user-files", None, list).await;
    let info = app.file_get("/sync/get-user-file-info", token, HOME);
    report
        .time("GET /sync/get-user-file-info", None, info)
        .await;
    let name = "GET /sync/download-user-file, packed by the server";
    let download = report.time(name, None, app.download(token, HOME));
    let alone = client_open(app, token, group).await;
    let file_id = FileId::parse(HOME).unwrap();
    let open = async {
        while app.state.budgets.queued(&file_id) == 0 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        client_open(app, token, group).await
    };
    let pack = Instant::now();
    tokio::pin!(download);
    let ((zip, alongside), stall) = longest_stall(async {
        let alongside = tokio::select! {
            time = open => time,
            _ = &mut download => panic!("Actual's open waited for the five-year packed download"),
        };
        (download.await, alongside)
    })
    .await;
    eprintln!(
        "Actual client open: {} ms alone, {} ms alongside a {} ms pack",
        alone.as_millis(),
        alongside.as_millis(),
        pack.elapsed().as_millis()
    );
    assert_eq!(zip.status.as_u16(), 200);
    eprintln!(
        "the packed budget is {} bytes; the longest stall while packing was {} ms",
        zip.body.len(),
        stall.as_millis()
    );
    assert!(
        stall < MOST_PACKING_STALL,
        "packing held the thread for {} ms",
        stall.as_millis()
    );
}

async fn worker_jobs(app: &mut TestApp, report: &mut Report, token: &str) {
    let bank = FakeBank::start().await;
    let bridge = worker(app, true, None);
    app.set_bridge(bridge.clone());
    let upkeep = bridge.run_file(HOME, false, Utc::now());
    let name = "worker run: inbox upkeep, no bank due";
    let summary = report.time(name, None, upkeep).await.unwrap();
    assert_eq!(summary.failed_steps, 0);

    let made = app
        .api_made(
            "/bank-connections",
            token,
            json!({"setup_token": bank.token()}),
        )
        .await;
    let connection = made["id"].as_str().unwrap();
    let day = |back: i64| {
        (Utc::now() - TimeDelta::days(back))
            .date_naive()
            .to_string()
    };
    let bought: Vec<Value> = (0..200)
        .map(|index| {
            let payee = format!("Invented payee {:04}", index % 80);
            bank_transaction(
                &format!("B-{index}"),
                &day(1 + index % 20),
                "-12.34",
                &payee,
            )
        })
        .collect();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "88.00",
        bought,
    )]);
    let link = json!({"account_id": "acct-0", "external_name": "Everyday Checking"});
    let path = format!("/bank-connections/{connection}/links/ACT-1");
    app.api_ok(Method::PUT, &path, token, Some(link)).await;
    let run = bridge.run_file(HOME, true, Utc::now());
    let name = "worker run: bank sync of 200 transactions, then upkeep";
    let summary = report.time(name, None, run).await.unwrap();
    assert_eq!((summary.failed_steps, summary.syncs.len()), (0, 1));

    let prune = bridge.prune_records(Utc::now() + TimeDelta::days(4_000));
    let name = "worker: record retention";
    report.time(name, None, prune).await.unwrap();
    let retention = fgbudget_notices::Retention {
        max_age_days: 30,
        max_count: 1_000,
    };
    let prune = fgbudget_notices::prune(&app.db, retention, Utc::now());
    report.time("notice retention", None, prune).await.unwrap();
}

const STORED_RECORDS: i64 = 20_000;

/// The log kept in its file at a size worth an index: a page, a deep range and a search.
async fn stored_log(app: &mut TestApp, report: &mut Report, token: &str) {
    let dir = tempfile::tempdir().unwrap();
    let store = LogStore::open(&dir.path().join("logs.db")).await.unwrap();
    let record = |number: i64| LogEntry {
        seq: 0,
        at_ms: number * 1_000,
        level: Level::Info,
        target: "fgbudget_invented".to_owned(),
        message: format!("an invented line, number {number:05}"),
        fields: json!({ "attempt": number })
            .as_object()
            .cloned()
            .unwrap_or_default(),
    };
    let records: Vec<LogEntry> = (1..=STORED_RECORDS).map(record).collect();
    for batch in records.chunks(1_000) {
        store.write(batch).await.unwrap();
    }
    app.set_observe(Observe {
        log_store: Some(Arc::new(store)),
        ..Observe::default()
    });
    for path in [
        "/logs/page?order=newest",
        "/logs/page?order=oldest",
        "/logs/page?text=number%2000042",
        "/logs/page?text=invented%20line&since=5000000&until=6000000",
        "/logs?since=5000000&until=6000000",
    ] {
        let found = read(app, report, path, token, None).await;
        let items = found.get("items").unwrap_or(&found);
        assert!(!items.as_array().unwrap().is_empty(), "{path}");
    }
}

/// Proposals over the same budget: one that files fifty rows is stored, read, approved and
/// another rejected, then ten small ones are approved in one request.
async fn proposals(app: &TestApp, report: &mut Report, token: &str) {
    // Rows a person may still file: no split, transfer or inbox question, and none of the
    // account the writes reconciled.
    let is_plain = |entry: &usize| entry % 20 >= 2 && entry % 50 != 7 && entry % 8 != 7;
    let filing = |from: usize| {
        let plain = (from..).filter(is_plain).take(50);
        let rows: Vec<String> = plain.map(|entry| format!("tx-{entry:05}")).collect();
        let action = json!({
            "type": "set_category", "transaction_ids": rows, "category_id": "cat-5-5",
        });
        json!({"action": action, "note": "an invented reason"})
    };
    let post = (Method::POST, "/proposals", "POST /proposals, 50 rows");
    let wanted = write(app, report, post, token, filing(1_000)).await;
    let wanted = wanted["id"].as_str().unwrap();
    let unwanted = app.api_made("/proposals", token, filing(2_000)).await;
    let unwanted = unwanted["id"].as_str().unwrap();
    for path in ["/proposals/page", "/proposals/counts", "/activity/page"] {
        read(app, report, path, token, None).await;
    }
    let path = format!("/proposals/{wanted}");
    let one = app.api_get(&path, token);
    report.time("GET /proposals/{id}", None, one).await;
    let path = format!("/proposals/{wanted}/approve");
    let approve = app.api_ok(Method::POST, &path, token, None);
    let name = "POST /proposals/{id}/approve, 50 rows";
    let decision = report.time(name, None, approve).await;
    assert_eq!(decision["proposal"]["state"], "applied", "the fifty rows");
    // A row already under the category is left out of the count.
    let affected = decision["proposal"]["preview"]["affected"].as_u64();
    assert!(affected.is_some_and(|rows| rows >= 45), "about fifty rows");
    let path = format!("/proposals/{unwanted}/reject");
    let reject = app.api_ok(Method::POST, &path, token, None);
    let name = "POST /proposals/{id}/reject";
    report.time(name, None, reject).await;

    let mut ids = Vec::new();
    for index in 0..10 {
        let name = format!("Invented proposed category {index}");
        let action = json!({"type": "create_category", "group_id": "group-6", "name": name});
        let made = app.api_made("/proposals", token, json!({ "action": action }));
        ids.push(made.await["id"].clone());
    }
    let post = (
        Method::POST,
        "/proposals/bulk",
        "POST /proposals/bulk, 10 proposals",
    );
    let approve = json!({"ids": ids, "action": {"type": "approve"}});
    let done = write(app, report, post, token, approve).await;
    assert_eq!(done["applied"], 10, "ten small proposals: {done}");
}

#[tokio::test]
async fn perf_a_five_year_budget_stays_inside_its_statement_and_time_budgets() {
    let mut app = TestApp::new().await;
    let token = app.sign_in(ada()).await;
    let (_, group) = app.uploaded(&token, HOME).await;
    let log = large::log();
    eprintln!("the fixture is {} messages", log.messages.len());
    let mut report = Report::with_limits(LIMITS);
    fill(&app, &mut report, &token, &group, &log).await;
    seed_server_rows(&app, &log).await;
    for _ in 0..20 {
        app.key(&token, true).await;
    }
    app.set_bridge(worker(&app, true, None));

    reads(&app, &mut report, &token).await;
    sync_routes(&app, &mut report, &token, &group, &log).await;

    // A restart: nothing open, so the next read opens the live copy from disk.
    app.restart();
    app.set_bridge(worker(&app, true, None));
    // The copy holds its log, so opening it replays nothing.
    let cold = Limit {
        statements: 40,
        millis: 5000,
    };
    read(&app, &mut report, "/accounts", &token, Some(cold)).await;
    read(&app, &mut report, "/transactions", &token, None).await;

    writes(&app, &mut report, &token).await;
    worker_jobs(&mut app, &mut report, &token).await;
    app.set_proposals(on());
    proposals(&app, &mut report, &token).await;
    app.set_recurring(recurring::on());
    perf_recurring::recurring(&app, &mut report, &token).await;
    perf_assistant::assistant(&mut app, &mut report, &token).await;
    perf_mcp::tools(&mut app, &mut report, &token).await;
    stored_log(&mut app, &mut report, &token).await;

    let over = report.finish();
    assert!(over.is_empty(), "over budget: {over:#?}");
    if KEEP_REPORT {
        panic!("kept for the report");
    }
}
