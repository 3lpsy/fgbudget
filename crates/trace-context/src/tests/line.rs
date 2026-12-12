//! The one line a unit logs when it ends, read back through the logging crate's capture.

use std::sync::Arc;
use std::time::Duration;

use fgbudget_logging::{Level, LogBuffer, LogEntry, LogQuery};

use crate::{
    Operation, Unit, note_peer, note_resends, note_status, note_upstream_code, operation_result,
    set_slow_outbound_threshold, slow_outbound_threshold, traceparent,
};

// The slow threshold is one setting for the process, so tests that read a line wait in turn.
pub(super) static LINES: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(super) fn capture() -> (Arc<LogBuffer>, tracing::subscriber::DefaultGuard) {
    let buffer = Arc::new(LogBuffer::new(1_000, 1024 * 1024));
    let guard = fgbudget_logging::capture(buffer.clone());
    (buffer, guard)
}

/// What was logged, oldest first.
pub(super) fn lines(buffer: &LogBuffer) -> Vec<LogEntry> {
    let mut found = buffer.search(&LogQuery::default(), 0, 1_000).0;
    found.reverse();
    found
}

pub(super) fn text(entry: &LogEntry, field: &str) -> Option<String> {
    entry.fields.get(field)?.as_str().map(str::to_owned)
}

#[tokio::test]
async fn a_failed_outbound_call_is_one_warning_with_what_it_noted() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let unit = Unit::new(Operation::ModelChat)
        .with_model("local/model:q4")
        .with_budget("budget-1")
        .with_run("run-1");
    let failed: Result<(), &str> = unit
        .run_result(async {
            note_peer("models.example:8443", Some("/v1/chat/completions"));
            note_status(503);
            note_resends(2);
            note_upstream_code("rate_limit_exceeded");
            Err("the model endpoint answered 503")
        })
        .await;
    assert!(failed.is_err());
    let lines = lines(&buffer);
    let [line] = &lines[..] else {
        panic!("one call is one line: {lines:?}");
    };
    assert_eq!(
        (line.level, line.message.as_str()),
        (Level::Warn, "outbound call failed")
    );
    assert_eq!(text(line, "op").as_deref(), Some("model.chat"));
    assert_eq!(text(line, "destination").as_deref(), Some("model"));
    assert_eq!(
        text(line, "peer_host").as_deref(),
        Some("models.example:8443")
    );
    assert_eq!(
        text(line, "peer_path").as_deref(),
        Some("/v1/chat/completions")
    );
    assert_eq!(
        text(line, "upstream_code").as_deref(),
        Some("rate_limit_exceeded")
    );
    assert_eq!(
        text(line, "error").as_deref(),
        Some("the model endpoint answered 503")
    );
    assert_eq!(text(line, "budget_id").as_deref(), Some("budget-1"));
    assert_eq!(text(line, "run_id").as_deref(), Some("run-1"));
    assert_eq!(text(line, "model").as_deref(), Some("local/model:q4"));
    assert_eq!(line.fields["status"], 503);
    assert_eq!(line.fields["attempts"], 3);
    assert!(line.fields["elapsed_ms"].is_u64());
    // No provider is installed, so there is no trace to name.
    assert!(!line.fields.contains_key("trace_id"));
}

#[tokio::test]
async fn an_answered_outbound_call_is_one_debug_line_and_a_refusal_a_warning() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let answered: Result<u16, &str> = operation_result(Operation::SimplefinAccounts, async {
        note_peer("bridge.example", Some("/simplefin/accounts"));
        note_status(200);
        Ok(200)
    })
    .await;
    assert_eq!(answered, Ok(200));
    // The call itself returned, but a redirect is no answer.
    let redirected: Result<u16, &str> = operation_result(Operation::SimplefinAccounts, async {
        note_peer("bridge.example", Some("/simplefin/accounts"));
        note_status(307);
        Ok(307)
    })
    .await;
    assert_eq!(redirected, Ok(307));
    let lines = lines(&buffer);
    let [fine, refused] = &lines[..] else {
        panic!("two calls are two lines: {lines:?}");
    };
    assert_eq!(
        (fine.level, fine.message.as_str()),
        (Level::Debug, "outbound call finished")
    );
    assert_eq!(fine.fields["attempts"], 1);
    assert_eq!(
        (refused.level, refused.message.as_str()),
        (Level::Warn, "outbound call failed")
    );
    assert_eq!(refused.fields["status"], 307);
    assert_eq!(text(refused, "destination").as_deref(), Some("simplefin"));
    assert!(!refused.fields.contains_key("error"));
}

#[tokio::test]
async fn a_peer_with_a_credential_or_a_query_is_never_on_the_line() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let unit = Unit::new(Operation::SimplefinClaim);
    unit.run(async {
        // Userinfo is no host, and a query is no path.
        note_peer(
            "planted-user:planted-secret@bridge.example",
            Some("/accounts"),
        );
        note_status(200);
    })
    .await;
    let unit = Unit::new(Operation::SimplefinClaim);
    unit.run(async {
        note_peer("bridge.example", Some("/claim?token=planted-secret"));
        note_upstream_code("a message that quotes planted-secret");
        note_status(200);
    })
    .await;
    let lines = lines(&buffer);
    let [first, second] = &lines[..] else {
        panic!("two calls are two lines: {lines:?}");
    };
    assert!(!first.fields.contains_key("peer_host"));
    assert_eq!(text(second, "peer_host").as_deref(), Some("bridge.example"));
    assert!(!second.fields.contains_key("peer_path"));
    for line in &lines {
        let all = whole(line);
        assert!(!all.contains("planted"), "a secret was logged: {all}");
    }
}

fn whole(entry: &LogEntry) -> String {
    let fields: Vec<String> = entry
        .fields
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    format!("{} {}", entry.message, fields.join(" "))
}

#[tokio::test]
async fn an_outbound_call_dropped_mid_flight_says_it_was_cancelled() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let unit = Unit::new(Operation::StorageGet);
    let call = unit.run(async {
        note_peer("bucket.example", None);
        std::future::pending::<()>().await;
    });
    // The deadline of a request drops its work the same way.
    let waited = tokio::time::timeout(Duration::from_millis(20), call).await;
    assert!(waited.is_err());
    let lines = lines(&buffer);
    let [line] = &lines[..] else {
        panic!("one call is one line: {lines:?}");
    };
    assert_eq!(
        (line.level, line.message.as_str()),
        (Level::Warn, "outbound call cancelled")
    );
    assert_eq!(text(line, "op").as_deref(), Some("s3.get"));
    assert_eq!(text(line, "peer_host").as_deref(), Some("bucket.example"));
}

#[tokio::test]
async fn a_slow_outbound_call_is_warned_about_above_the_threshold_only() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let before = slow_outbound_threshold();
    set_slow_outbound_threshold(Duration::from_millis(5));
    Unit::new(Operation::OidcToken)
        .run(async {
            note_status(200);
            tokio::time::sleep(Duration::from_millis(25)).await;
        })
        .await;
    set_slow_outbound_threshold(Duration::ZERO);
    Unit::new(Operation::OidcToken)
        .run(async {
            note_status(200);
            tokio::time::sleep(Duration::from_millis(25)).await;
        })
        .await;
    set_slow_outbound_threshold(before);
    let lines = lines(&buffer);
    let [slow, unjudged] = &lines[..] else {
        panic!("two calls are two lines: {lines:?}");
    };
    assert_eq!(
        (slow.level, slow.message.as_str()),
        (Level::Warn, "slow outbound call")
    );
    assert_eq!(slow.fields["slow_outbound_ms"], 5);
    assert_eq!(unjudged.message, "outbound call finished");
}

#[tokio::test]
async fn work_inside_the_process_keeps_its_debug_line_and_names_its_budget() {
    let _turn = LINES.lock().await;
    let (buffer, _guard) = capture();
    let unit = Unit::new(Operation::WorkerRun)
        .with_budget("budget-1")
        .with_run("run-7");
    unit.run(async {
        tracing::info!(syncs = 0_u64, "worker run finished");
    })
    .await;
    let lines = lines(&buffer);
    let [inside, closing] = &lines[..] else {
        panic!("the unit's own line follows what it logged: {lines:?}");
    };
    assert_eq!(text(inside, "op").as_deref(), Some("worker.run"));
    assert_eq!(text(inside, "budget_id").as_deref(), Some("budget-1"));
    assert_eq!(text(inside, "run_id").as_deref(), Some("run-7"));
    assert_eq!(
        (closing.level, closing.message.as_str()),
        (Level::Debug, "operation finished")
    );
    assert_eq!(closing.fields["failed"], false);
    // With no provider there is nothing to hand an upstream either.
    assert_eq!(traceparent(), None);
}
