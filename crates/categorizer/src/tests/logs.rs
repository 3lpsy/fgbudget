//! What the categorizer logs: one line per model call, and a refused reply's outline at debug.
//! Planted text stands for what a bank or a model may say; none of it may reach a line.

use std::sync::Arc;

use axum::http::StatusCode;
use fgbudget_logging::{Level, LogBuffer, LogEntry, LogQuery};
use serde_json::Value;

use super::{categories, categorizer, model_server, says, transaction};
use crate::CategorizerError;
use crate::shape::shape;
use crate::transport::refusal_code;

fn capture() -> (Arc<LogBuffer>, tracing::subscriber::DefaultGuard) {
    let buffer = Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024));
    let guard = fgbudget_logging::capture(buffer.clone());
    (buffer, guard)
}

/// The server's own lines, oldest first: the HTTP stack's are not its to word.
fn lines(buffer: &LogBuffer) -> Vec<LogEntry> {
    let mut found = buffer.search(&LogQuery::default(), 0, 10_000).0;
    found.retain(|line| line.target.starts_with("fgbudget"));
    found.reverse();
    found
}

fn whole(entry: &LogEntry) -> String {
    let fields = serde_json::to_string(&entry.fields).unwrap();
    format!("{} {fields}", entry.message)
}

fn named<'a>(lines: &'a [LogEntry], message: &str) -> &'a LogEntry {
    let found = lines.iter().find(|line| line.message == message);
    found.unwrap_or_else(|| panic!("no line says {message:?}: {lines:?}"))
}

#[test]
fn log_shape_keeps_the_schemas_words_and_masks_everything_else() {
    assert_eq!(
        shape(r#"{"category": "groceries", "confidence": 0.92, "reason": "Fernhill Market 4417"}"#),
        r#"{"category": "aaaaaaaaa", "confidence": 0.00, "reason": "aaaaaaaa aaaaaa 0000"}"#
    );
    assert_eq!(
        shape("Sure! Here is the JSON:\n```json\n{\"id\":\"t1\"}\n```"),
        "aaaa! aaaa aa aaa aaaa: ```json {\"id\":\"a0\"} ```"
    );
    assert_eq!(shape("caf\u{e9} \u{2615} 12"), "aaaa ? 00");
    assert_eq!(shape(&"x".repeat(500)).chars().count(), 200);
    assert_eq!(shape(""), "");
}

#[test]
fn log_refusal_code_is_the_machine_code_and_never_the_message() {
    let quoted =
        br#"{"error":{"message":"Fernhill Market","type":"rate_limit_error","code":"429"}}"#;
    assert_eq!(refusal_code(quoted).as_deref(), Some("429"));
    let typed = br#"{"error":{"message":"Fernhill Market","type":"rate_limit_error"}}"#;
    assert_eq!(refusal_code(typed).as_deref(), Some("rate_limit_error"));
    assert_eq!(
        refusal_code(br#"{"error":{"code":503}}"#).as_deref(),
        Some("503")
    );
    assert_eq!(refusal_code(b"<html>Bad gateway</html>"), None);
    assert_eq!(refusal_code(br#"{"error":"Fernhill Market"}"#), None);
}

#[tokio::test]
async fn log_a_refused_reply_is_a_debug_line_with_its_outline_and_no_text() {
    let (buffer, _guard) = capture();
    let (address, _seen) = model_server(says("Sure, Fernhill Market 4417 is groceries.")).await;
    let answer = categorizer(address)
        .categorize(&categories(), &[], &transaction("POS 4417 FERNHILL MARKET"))
        .await;
    assert!(matches!(answer, Err(CategorizerError::MalformedReply(_))));
    let lines = lines(&buffer);
    let refused = named(&lines, "the categorizer's reply was unusable");
    assert_eq!(refused.level, Level::Debug);
    assert_eq!(refused.fields["reason"], "malformed");
    assert_eq!(refused.fields["finish_reason"], "stop");
    assert_eq!(refused.fields["reply_chars"], 40);
    assert_eq!(
        refused.fields["reply_shape"],
        "aaaa, aaaaaaaa aaaaaa 0000 aa aaaaaaaaa."
    );
    let called = named(&lines, "outbound call finished");
    assert_eq!(called.level, Level::Debug);
    assert_eq!(called.fields["op"], "model.chat");
    assert_eq!(called.fields["destination"], "model");
    assert_eq!(called.fields["model"], "gemma-3-12b");
    assert_eq!(called.fields["peer_path"], "/v1/chat/completions");
    assert_eq!(called.fields["status"], 200);
    assert_eq!(called.fields["attempts"], 1);
    for line in &lines {
        let text = whole(line);
        assert!(line.level < Level::Warn, "one bad reply warned: {text}");
        assert!(!text.contains("Fernhill"), "reply text was logged: {text}");
        assert!(!text.contains("FERNHILL"), "a payee was logged: {text}");
        assert!(!text.contains("4417"), "a number was logged: {text}");
    }
}

#[tokio::test]
async fn log_a_refusing_endpoint_is_one_warning_with_its_status_and_code() {
    let (buffer, _guard) = capture();
    let body = r#"{"error":{"message":"POS 4417 FERNHILL MARKET is too long","type":"invalid_request_error"}}"#;
    let refuse = move |_: &Value| (StatusCode::SERVICE_UNAVAILABLE, body.to_owned());
    let (address, seen) = model_server(refuse).await;
    let answer = categorizer(address)
        .categorize(&categories(), &[], &transaction("POS 4417 FERNHILL MARKET"))
        .await;
    assert!(matches!(answer, Err(CategorizerError::Status(503))));
    // A status would come back the same, so it is not asked again.
    assert_eq!(seen.lock().unwrap().len(), 1);
    let lines = lines(&buffer);
    let warnings: Vec<&LogEntry> = lines
        .iter()
        .filter(|line| line.level >= Level::Warn)
        .collect();
    let [failed] = &warnings[..] else {
        panic!("one failed call is one warning: {lines:?}");
    };
    assert_eq!(failed.message, "outbound call failed");
    assert_eq!(failed.fields["status"], 503);
    assert_eq!(failed.fields["upstream_code"], "invalid_request_error");
    assert_eq!(failed.fields["error"], "the model endpoint answered 503");
    assert_eq!(failed.fields["peer_host"], address.to_string());
    assert!(failed.fields["elapsed_ms"].is_u64());
    for line in &lines {
        let text = whole(line);
        assert!(
            !text.contains("FERNHILL"),
            "upstream text was logged: {text}"
        );
    }
}
