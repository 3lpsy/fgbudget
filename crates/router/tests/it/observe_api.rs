use crate::support;

use std::sync::Arc;

use crate::support::api::{HOME, keys};
use crate::support::bridge::worker;
use crate::support::{TestApp, three_users};
use axum::http::{Method, StatusCode};
use fgbudget_activity::{Activity, jobs};
use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_config::Rum;
use fgbudget_handlers::Observe;
use fgbudget_log_store::LogStore;
use fgbudget_logging::{Level, LogBuffer, LogEntry};
use fgbudget_notices::{Notice, Source, codes, try_report};
use serde_json::{Value, json};

async fn ids(app: &TestApp, path: &str, credential: &str) -> Vec<i64> {
    let listed = app.api_get(path, credential).await;
    let listed = listed.as_array().unwrap();
    listed.iter().map(|n| n["id"].as_i64().unwrap()).collect()
}

async fn unread(app: &TestApp, credential: &str) -> u64 {
    let count = app.api_get("/notices/unread-count", credential).await;
    count["unread"].as_u64().unwrap()
}

#[tokio::test]
async fn notices_api_scoping_a_member_sees_their_budgets_and_an_admin_everything() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    let failure = Notice::error(
        Source::BankSync,
        codes::BANK_SYNC_FAILED,
        "The bank is down",
    )
    .for_budget(HOME)
    .with_detail(json!({ "status": 502, "access_url": "https://u:p@bridge.example.com" }));
    let mine = try_report(&app.db, failure.clone()).await.unwrap().id;
    try_report(&app.db, failure).await.unwrap();
    let global = Notice::warning(
        Source::Worker,
        codes::WORKER_PASS_FAILED,
        "The worker stopped",
    );
    let global = try_report(&app.db, global).await.unwrap().id;

    // The owner of the budget sees its notice and not the server's own.
    assert_eq!(ids(&app, "/notices", &bo).await, [mine]);
    assert_eq!(unread(&app, &bo).await, 1);
    let listed = app.api_get("/notices", &bo).await;
    let notice = &listed[0];
    assert_eq!(
        keys(notice),
        [
            "budget_id",
            "code",
            "count",
            "detail",
            "first_seen_at",
            "id",
            "is_read",
            "last_seen_at",
            "message",
            "severity",
            "source"
        ]
    );
    assert_eq!(notice["severity"], "error");
    assert_eq!(notice["source"], "bank-sync");
    assert_eq!(notice["code"], "bank-sync-failed");
    assert_eq!(notice["budget_id"], HOME);
    assert_eq!(notice["count"], 2);
    assert_eq!(notice["is_read"], false);
    assert_eq!(notice["detail"], json!({ "status": 502 }));

    // Someone the budget is not shared with sees nothing and can change nothing.
    assert!(ids(&app, "/notices", &cy).await.is_empty());
    assert_eq!(unread(&app, &cy).await, 0);
    for action in ["read", "dismiss"] {
        for id in [mine, global] {
            let path = format!("/notices/{id}/{action}");
            app.api_refused(Method::POST, &path, &cy, None, StatusCode::NOT_FOUND)
                .await;
        }
    }
    // The server's own notice is not the owner's to touch either.
    let path = format!("/notices/{global}/dismiss");
    app.api_refused(Method::POST, &path, &bo, None, StatusCode::NOT_FOUND)
        .await;

    // An admin sees all of them, newest first, and can narrow the list.
    assert_eq!(ids(&app, "/notices", &ada).await, [global, mine]);
    assert_eq!(unread(&app, &ada).await, 2);
    assert_eq!(ids(&app, "/notices?severity=warning", &ada).await, [global]);
    assert_eq!(ids(&app, "/notices?source=bank-sync", &ada).await, [mine]);
    let page = app
        .api(Method::GET, "/notices?size=1&page=1", Some(&ada), None)
        .await;
    assert_eq!(
        page.json()["paginator"],
        json!({ "page": 1, "size": 1, "pages": 2, "total": 2 })
    );
    for bad in [
        "/notices?severity=fatal",
        "/notices?size=0",
        "/notices?nope=1",
        "/notices/0/read",
    ] {
        let method = if bad.ends_with("read") {
            Method::POST
        } else {
            Method::GET
        };
        let reply = app.api(method, bad, Some(&ada), None).await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{bad}: {}",
            reply.body
        );
    }

    // Reading clears the badge for everyone who sees the notice; dismissing removes it.
    app.api_ok(Method::POST, &format!("/notices/{mine}/read"), &bo, None)
        .await;
    assert_eq!(unread(&app, &bo).await, 0);
    assert_eq!(unread(&app, &ada).await, 1);
    assert!(ids(&app, "/notices?unread=true", &bo).await.is_empty());
    assert_eq!(ids(&app, "/notices", &bo).await, [mine]);
    app.api_ok(Method::POST, &format!("/notices/{mine}/dismiss"), &bo, None)
        .await;
    assert!(ids(&app, "/notices", &bo).await.is_empty());
    assert_eq!(ids(&app, "/notices", &ada).await, [global]);
}

#[tokio::test]
async fn logs_are_for_admins_and_filter_newest_first() {
    let mut app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    let logs = Arc::new(LogBuffer::new(1_000, 1024 * 1024));
    app.set_observe(Observe {
        logs: logs.clone(),
        ..Observe::default()
    });
    let _capture = fgbudget_logging::capture(logs.clone());
    tracing::warn!(target: "fgbudget_invented", client_secret = "s3cr3t", attempt = 1, "first invented warning");
    tracing::warn!(target: "fgbudget_invented", attempt = 2, "second invented warning");
    tracing::info!(target: "fgbudget_other", "an invented note");

    let code = app
        .api_refused(Method::GET, "/logs", &bo, None, StatusCode::FORBIDDEN)
        .await;
    assert_eq!(code, "unauthorized");

    let found = app
        .api_get("/logs?level=warn&target=fgbudget_invented", &ada)
        .await;
    let found = found.as_array().unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0]["message"], "second invented warning");
    assert_eq!(
        keys(&found[1]),
        [
            "at_ms",
            "fields",
            "level",
            "message",
            "request_id",
            "seq",
            "target"
        ]
    );
    assert_eq!(found[1]["level"], "warn");
    assert_eq!(found[1]["fields"], json!({ "attempt": 1 }));
    assert_eq!(found[1]["request_id"], Value::Null);
    assert!(found[0]["seq"].as_u64() > found[1]["seq"].as_u64());

    let oldest = app
        .api_get("/logs?order=oldest&target=fgbudget_invented", &ada)
        .await;
    assert_eq!(oldest[0]["message"], "first invented warning");
    let ended = app.api_get("/logs?until=0&level=trace", &ada).await;
    assert!(ended.as_array().unwrap().is_empty());
    let one = app.api_get("/logs?text=SECOND%20invented", &ada).await;
    assert_eq!(one.as_array().unwrap().len(), 1);
    let none = app
        .api_get("/logs?since=99999999999999&level=trace", &ada)
        .await;
    assert!(none.as_array().unwrap().is_empty());

    // A request's own lines are found by the id its response carried.
    let reply = app.api(Method::POST, "/sign-out", Some(&bo), None).await;
    let id = reply.headers["x-request-id"].to_str().unwrap();
    let lines = app.api_get(&format!("/logs?request_id={id}"), &ada).await;
    let lines = lines.as_array().unwrap();
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|line| line["request_id"] == id));

    let page = app.api(Method::GET, "/logs?size=1", Some(&ada), None).await;
    assert_eq!(page.json()["data"].as_array().unwrap().len(), 1);
    assert!(page.json()["paginator"]["total"].as_u64().unwrap() >= 3);
    for bad in [
        "/logs?size=501",
        "/logs?level=loud",
        "/logs?since=-1",
        "/logs?until=-1",
        "/logs?since=2000&until=1000",
        "/logs/page?since=2000&until=1000",
        "/logs?order=sideways",
        "/logs/page?order=sideways",
        "/logs?nope=1",
    ] {
        let reply = app.api(Method::GET, bad, Some(&ada), None).await;
        assert_eq!(
            reply.status,
            StatusCode::BAD_REQUEST,
            "{bad}: {}",
            reply.body
        );
    }
}

/// One invented record a second after the one before it.
fn stored(second: i64, level: Level, message: &str) -> LogEntry {
    let fields = json!({ "request_id": format!("req-{second}"), "attempt": second });
    LogEntry {
        seq: 0,
        at_ms: second * 1_000,
        level,
        target: "fgbudget_invented".to_owned(),
        message: message.to_owned(),
        fields: fields.as_object().cloned().unwrap_or_default(),
    }
}

#[tokio::test]
async fn logs_come_from_the_store_when_it_is_kept_in_either_order_by_range_and_by_text() {
    let mut app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    let dir = tempfile::tempdir().unwrap();
    let store = LogStore::open(&dir.path().join("logs.db")).await.unwrap();
    let records = [
        stored(1, Level::Info, "stored before the restart"),
        stored(2, Level::Warn, "a stored warning"),
        stored(3, Level::Info, "stored after the restart"),
        stored(4, Level::Error, "a stored failure"),
    ];
    store.write(&records).await.unwrap();
    // The buffer is empty, as after a restart: everything read comes from the file.
    app.set_observe(Observe {
        log_store: Some(Arc::new(store)),
        ..Observe::default()
    });
    let said = |found: &Value| -> Vec<String> {
        let lines = found.as_array().unwrap().iter();
        lines
            .map(|line| line["message"].as_str().unwrap().to_owned())
            .collect()
    };
    let target = "target=fgbudget_invented";

    let newest = app.api_get(&format!("/logs?{target}"), &ada).await;
    assert_eq!(said(&newest)[0], "a stored failure");
    assert_eq!(newest[0]["request_id"], "req-4");
    assert_eq!(newest[0]["fields"], json!({ "attempt": 4 }));
    let oldest = app
        .api_get(&format!("/logs?{target}&order=oldest"), &ada)
        .await;
    assert_eq!(said(&oldest)[0], "stored before the restart");
    let ranged = app
        .api_get(&format!("/logs?{target}&since=2000&until=3000"), &ada)
        .await;
    assert_eq!(
        said(&ranged),
        ["stored after the restart", "a stored warning"]
    );
    let found = app
        .api_get(&format!("/logs?{target}&text=THE%20restart"), &ada)
        .await;
    assert_eq!(found.as_array().unwrap().len(), 2);
    let loud = app
        .api_get(&format!("/logs?{target}&level=warn"), &ada)
        .await;
    assert_eq!(loud.as_array().unwrap().len(), 2);
    let one = app.api_get("/logs?request_id=req-2", &ada).await;
    assert_eq!(said(&one), ["a stored warning"]);

    let path = format!("/logs/page?{target}&order=oldest");
    let (paged, pages) = app.pages(&path, &ada, 3).await;
    assert_eq!(pages, 2);
    let seqs: Vec<u64> = paged
        .iter()
        .map(|line| line["seq"].as_u64().unwrap())
        .collect();
    assert_eq!(seqs, [1, 2, 3, 4]);
    let (back, _) = app.pages(&format!("/logs/page?{target}"), &ada, 3).await;
    assert_eq!(back[0]["seq"], 4);

    let denied = StatusCode::FORBIDDEN;
    for path in ["/logs", "/logs/page"] {
        let code = app.api_refused(Method::GET, path, &bo, None, denied);
        assert_eq!(code.await, "unauthorized");
    }
}

#[tokio::test]
async fn status_endpoint_reports_switches_and_jobs_and_no_secret() {
    let mut app = TestApp::new().await;
    let (_, bo, _) = three_users(&app).await;
    let quiet = app.api_get("/status", &bo).await;
    assert_eq!(
        keys(&quiet),
        [
            "ai_categorization_enabled",
            "ai_model",
            "bank_sync_enabled",
            "budgets",
            "jobs",
            "log_buffer",
            "open_budget_capacity",
            "open_budgets",
            "receipt_inbox_enabled",
            "rum_enabled",
            "tracing_enabled",
            "uptime_secs",
            "worker_enabled"
        ]
    );
    assert_eq!(quiet["worker_enabled"], false);
    assert_eq!(quiet["ai_model"], Value::Null);
    assert_eq!(quiet["jobs"], json!([]));
    assert_eq!(quiet["budgets"], json!([]));
    assert_eq!(quiet["log_buffer"], json!({"events": 0, "bytes": 0}));
    assert!(quiet["uptime_secs"].as_u64().unwrap() < 600);
    assert!(quiet["open_budget_capacity"].as_u64().unwrap() >= 1);

    let activity = Activity::new();
    activity.declare(jobs::BANK_SYNC, true);
    activity.declare(jobs::MAIL, false);
    activity.started(jobs::BANK_SYNC, 1_794_000_000);
    activity.finished(jobs::BANK_SYNC, 1_794_000_030, false);
    activity.scheduled(jobs::BANK_SYNC, Some(1_794_000_930));
    let model = FakeModel::start().await;
    app.set_bridge(worker(&app, true, Some(&model)));
    app.set_observe(Observe {
        activity: Arc::new(activity),
        tracing_enabled: true,
        ..Observe::default()
    });
    let busy = app.api_get("/status", &bo).await;
    assert_eq!(busy["worker_enabled"], false);
    assert_eq!(busy["bank_sync_enabled"], true);
    assert_eq!(busy["receipt_inbox_enabled"], false);
    assert_eq!(busy["ai_categorization_enabled"], true);
    assert_eq!(busy["ai_model"], "invented-model");
    assert_eq!(busy["tracing_enabled"], true);
    assert_eq!(busy["rum_enabled"], false);
    assert_eq!(
        busy["jobs"],
        json!([
            { "name": "bank-sync", "enabled": true, "running": false,
              "last_run_at": 1_794_000_030_i64, "last_ok": false,
              "next_run_at": 1_794_000_930_i64 },
            { "name": "mail", "enabled": false, "running": false,
              "last_run_at": null, "last_ok": null, "next_run_at": null },
        ])
    );
    // The deprecated switches and the public list are one list.
    let about = app.api(Method::GET, "/about", None, None).await;
    let features = about.json()["data"]["features"].take();
    assert_eq!(
        features,
        json!({"worker": false, "bank_sync": true, "categorizer": true, "auto_apply": false,
               "receipts": false, "backups": false, "tracing": true, "rum": false,
               "proposals": false, "recurring": false, "mail": false, "reference": false, "mcp": false, "assistant": false})
    );
}

#[tokio::test]
async fn status_budget_jobs_list_only_the_budgets_the_caller_may_open() {
    let mut app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&bo, HOME).await;
    // Without the bridge services no budget has a job to show.
    assert_eq!(app.api_get("/status", &bo).await["budgets"], json!([]));

    app.set_bridge(worker(&app, true, None));
    let step = |name: &str| json!({ "name": name, "last_run_at": null, "last_ok": null, "next_run_at": null });
    let home = json!([{ "budget_id": HOME, "running": false,
                        "jobs": [step("bank-sync"), step("inbox")] }]);
    let owner = app.api_get("/status", &bo).await;
    assert_eq!(owner["budgets"], home);
    assert_eq!(keys(&owner["budgets"][0]), ["budget_id", "jobs", "running"]);
    // An admin sees every budget; someone the budget was not shared with sees none.
    assert_eq!(app.api_get("/status", &ada).await["budgets"], home);
    assert_eq!(app.api_get("/status", &cy).await["budgets"], json!([]));
    let anonymous = app.api(Method::GET, "/status", None, None).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn about_tells_the_locale_and_view_bounds_the_server_was_given() {
    let mut app = TestApp::new().await;
    let about = app.api(Method::GET, "/about", None, None).await;
    let data = about.json()["data"].take();
    assert_eq!(
        data["locale"],
        json!({"currency": "USD", "currency_symbol": "$", "decimal_places": 2,
               "number_format": "comma-dot", "first_day_of_week": 0,
               "date_format": "MM/dd/yyyy", "hide_fraction": false})
    );
    assert_eq!(
        data["views"],
        json!({"months_ahead": 24, "average_months": 6, "report_max_months": 24})
    );

    let mut scope = fgbudget_extractors::ScopeSettings::default();
    scope.locale.currency = "EUR".to_owned();
    scope.locale.currency_symbol = "€".to_owned();
    scope.locale.number_format = fgbudget_config::NumberFormat::DotComma;
    scope.locale.first_day_of_week = 1;
    scope.views.months_ahead = 3;
    app.set_scope(scope);
    let about = app.api(Method::GET, "/about", None, None).await;
    let data = about.json()["data"].take();
    assert_eq!(data["locale"]["currency"], "EUR");
    assert_eq!(data["locale"]["currency_symbol"], "€");
    assert_eq!(data["locale"]["number_format"], "dot-comma");
    assert_eq!(data["locale"]["first_day_of_week"], 1);
    assert_eq!(data["views"]["months_ahead"], 3);
}

#[tokio::test]
async fn rum_off_by_default_and_told_only_to_a_signed_in_caller() {
    let mut app = TestApp::new().await;
    let (token, _, _) = three_users(&app).await;
    let off = app.api_get("/rum-config", &token).await;
    assert_eq!(off["rum"], Value::Null);

    app.set_observe(Observe {
        rum: Some(Rum {
            site: "rum.example.com".to_owned(),
            organization: "example".to_owned(),
            client_token: "invented-public-token".to_owned(),
            service: "fgbudget".to_owned(),
            env: "production".to_owned(),
            session_sample_rate: 50,
        }),
        tracing_enabled: true,
        ..Observe::default()
    });
    // Neither the public `about` nor an anonymous caller ever sees the token.
    let about = app.api(Method::GET, "/about", None, None).await;
    assert!(!about.body.contains("client_token"), "{}", about.body);
    let anonymous = app.api(Method::GET, "/rum-config", None, None).await;
    assert_eq!(anonymous.status, StatusCode::UNAUTHORIZED);
    assert!(!anonymous.body.contains("invented"), "{}", anonymous.body);

    let mut rum = app.api_get("/rum-config", &token).await["rum"].take();
    // A build without a source revision names none; with one it is a 40-digit commit id.
    if let Some(revision) = rum.as_object_mut().unwrap().remove("source_revision") {
        assert_eq!(revision.as_str().unwrap().len(), 40);
    }
    assert_eq!(
        keys(&rum),
        [
            "client_token",
            "env",
            "organization",
            "service",
            "session_sample_rate",
            "site",
            "tracing_enabled",
            "version"
        ]
    );
    assert_eq!(rum["site"], "rum.example.com");
    assert_eq!(rum["organization"], "example");
    assert_eq!(rum["client_token"], "invented-public-token");
    assert_eq!(rum["session_sample_rate"], 50);
    assert_eq!(rum["tracing_enabled"], true);
    assert_eq!(rum["version"], support::TEST_SERVER_VERSION);
}
