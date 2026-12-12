use std::sync::Arc;

use serde_json::{Map, Value, json};
use tracing_subscriber::layer::SubscriberExt;

use crate::filter::directives;
use crate::layer::CaptureLayer;
use crate::output::Output;
use crate::record::Record;
use crate::render::{Format, render};
use crate::{Level, LogBuffer, LogOrder, LogQuery, is_denied_field};

/// Runs `emit` under a capturing subscriber and returns its records, oldest first.
fn captured(emit: impl FnOnce()) -> Vec<Record> {
    let output = Arc::new(Output::new(false, false));
    let subscriber = tracing_subscriber::registry().with(CaptureLayer::new(output.clone()));
    tracing::subscriber::with_default(subscriber, emit);
    output.take()
}

fn record(fields: Value) -> Record {
    let Value::Object(fields) = fields else {
        panic!("fields must be an object");
    };
    Record {
        at_ms: 1_700_000_000_123,
        level: Level::Warn,
        target: "fgbudget::test".to_owned(),
        message: "it happened".to_owned(),
        fields,
    }
}

#[test]
fn the_level_sets_the_filter_and_rust_log_replaces_it() {
    let info = directives(None, Level::Info);
    assert!(info.starts_with("info,"));
    assert!(info.contains("hyper=warn"));
    assert_eq!(directives(Some("  "), Level::Info), info);
    assert_eq!(directives(None, Level::Error), "error");
    assert_eq!(
        directives(Some("debug,hyper=trace"), Level::Info),
        "debug,hyper=trace"
    );
}

#[test]
fn an_event_carries_the_fields_of_its_spans() {
    let records = captured(|| {
        let span = tracing::info_span!("request", request_id = "abc", route = "/info");
        let _entered = span.enter();
        tracing::warn!(status = 502_u64, "the request failed");
    });
    let [record] = &records[..] else {
        panic!("one event is one record: {records:?}");
    };
    assert_eq!(
        (record.level, record.message.as_str()),
        (Level::Warn, "the request failed")
    );
    assert_eq!(record.fields["request_id"], "abc");
    assert_eq!(record.fields["route"], "/info");
    assert_eq!(record.fields["status"], 502);
}

#[test]
fn json_is_one_flat_object_whose_fixed_keys_no_field_replaces() {
    let line = render(
        &record(json!({"route": "/info", "level": "mine"})),
        Format::Json,
        false,
    );
    assert!(line.ends_with('\n'));
    let object: Map<String, Value> = serde_json::from_str(&line).unwrap();
    assert_eq!(object["timestamp"], "2023-11-14T22:13:20.123Z");
    assert_eq!(object["level"], "warn");
    assert_eq!(object["target"], "fgbudget::test");
    assert_eq!(object["message"], "it happened");
    assert_eq!(object["route"], "/info");
}

#[test]
fn text_is_one_readable_line_with_color_only_when_asked() {
    let plain = render(
        &record(json!({"route": "/x", "note": "two words"})),
        Format::Text,
        false,
    );
    assert_eq!(
        plain,
        "2023-11-14T22:13:20.123Z  WARN fgbudget::test: it happened note=\"two words\" route=/x\n"
    );
    let colored = render(&record(json!({})), Format::Text, true);
    assert!(colored.contains("\x1b["));
}

/// Runs `emit` under a layer that buffers, and returns the buffer.
fn buffered(max_events: usize, max_bytes: usize, emit: impl FnOnce()) -> Arc<LogBuffer> {
    let buffer = Arc::new(LogBuffer::new(max_events, max_bytes));
    let subscriber = tracing_subscriber::registry().with(CaptureLayer::buffering(buffer.clone()));
    tracing::subscriber::with_default(subscriber, emit);
    buffer
}

#[test]
fn redaction_drops_credential_fields_of_events_and_spans_before_they_are_kept() {
    let buffer = buffered(16, 64 * 1024, || {
        let span = tracing::info_span!("request", request_id = "r1", authorization = "Bearer s3");
        let _entered = span.enter();
        tracing::info!(
            token = "tok-1",
            session_token = "tok-2",
            client_secret = "sec-3",
            password = "pw-4",
            access_url = "https://user:pw-5@bridge.example.com",
            api_key = "fgb_6",
            setup_token = "tok-8",
            cookie = "ck-9",
            set_cookie = "ck-10",
            key_id = 7_u64,
            monkey = "kept",
            "signed in"
        );
    });
    let (entries, total) = buffer.search(&LogQuery::default(), 0, 10);
    assert_eq!(total, 1);
    let fields = &entries[0].fields;
    let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["key_id", "monkey", "request_id"]);
    let kept = serde_json::to_string(&entries[0].fields).unwrap();
    for secret in ["s3", "tok-", "sec-3", "pw-", "fgb_6", "ck-"] {
        assert!(!kept.contains(secret), "{secret} survived redaction");
    }
    assert!(is_denied_field("Authorization") && is_denied_field("simplefin.access_url_file"));
    assert!(!is_denied_field("revoked_key_id") && !is_denied_field("keyboard"));
}

#[test]
fn the_ring_buffer_is_bounded_by_count_and_drops_the_oldest() {
    let buffer = buffered(3, 64 * 1024, || {
        for n in 0..5_u64 {
            tracing::info!(n, "event");
        }
    });
    let (entries, total) = buffer.search(&LogQuery::default(), 0, 10);
    assert_eq!(total, 3);
    let kept: Vec<u64> = entries
        .iter()
        .map(|e| e.fields["n"].as_u64().unwrap())
        .collect();
    assert_eq!(kept, [4, 3, 2], "newest first");
    assert_eq!(entries[0].seq, 5);
    // A page past the end is empty, and the total still says how many match.
    assert_eq!(buffer.search(&LogQuery::default(), 1, 2).0.len(), 1);
    assert_eq!(buffer.search(&LogQuery::default(), 2, 2), (Vec::new(), 3));
}

#[test]
fn the_ring_buffer_is_bounded_by_bytes_and_refuses_what_cannot_fit() {
    let long = "x".repeat(300);
    let buffer = buffered(1_000, 1_000, || {
        for _ in 0..10 {
            tracing::info!("{long}");
        }
        tracing::info!("{}", "y".repeat(5_000));
    });
    let (held, bytes) = buffer.usage();
    assert!(bytes <= 1_000, "{bytes} bytes held");
    assert_eq!(held, 2);
    buffer.set_limits(1, 1_000);
    assert_eq!(buffer.usage().0, 1);
    // A buffer with no room keeps nothing.
    let off = buffered(0, 1_000, || tracing::error!("lost"));
    assert_eq!(off.usage(), (0, 0));
}

#[test]
fn a_query_narrows_by_level_target_text_request_and_time() {
    let buffer = buffered(16, 64 * 1024, || {
        tracing::debug!(target: "fgbudget_worker::run", request_id = "aa", "quiet");
        tracing::warn!(target: "fgbudget_worker::run", request_id = "bb", "Bank sync failed");
        tracing::error!(target: "fgbudget_router", request_id = "bb", "boom");
    });
    let count = |query: LogQuery| buffer.search(&query, 0, 10).1;
    let level = |level| LogQuery {
        level: Some(level),
        ..LogQuery::default()
    };
    assert_eq!(count(level(Level::Warn)), 2);
    assert_eq!(count(level(Level::Error)), 1);
    assert_eq!(
        count(LogQuery {
            target_prefix: Some("fgbudget_worker".into()),
            ..LogQuery::default()
        }),
        2
    );
    assert_eq!(
        count(LogQuery {
            text: Some("bank SYNC".into()),
            ..LogQuery::default()
        }),
        1
    );
    // The target is text too: where a line was logged finds it.
    assert_eq!(
        count(LogQuery {
            text: Some("Worker::RUN".into()),
            ..LogQuery::default()
        }),
        2
    );
    assert_eq!(
        count(LogQuery {
            request_id: Some("bb".into()),
            ..LogQuery::default()
        }),
        2
    );
    assert_eq!(
        count(LogQuery {
            since_ms: Some(i64::MAX),
            ..LogQuery::default()
        }),
        0
    );
    assert_eq!(Level::parse("warn"), Some(Level::Warn));
    assert_eq!(Level::parse("WARN"), None);
}

/// A setting's variable as a log field would name it: `FGBUDGET_OPENID_CLIENT_SECRET_FILE`
/// is `openid_client_secret_file`, and its value `openid_client_secret`.
fn field_names(variable: &str) -> Vec<String> {
    let name = variable
        .trim_start_matches("FGBUDGET_")
        .to_ascii_lowercase();
    let value = name.trim_end_matches("_file").to_owned();
    let dotted = value.replacen('_', ".", 1);
    vec![name, value, dotted]
}

#[test]
fn redaction_covers_every_secret_setting_the_configuration_knows() {
    assert!(fgbudget_config::SECRET_VARIABLES.len() >= 8);
    let mut fields = Map::new();
    for variable in fgbudget_config::SECRET_VARIABLES {
        for name in field_names(variable) {
            assert!(
                is_denied_field(&name),
                "{name} of {variable} would be logged"
            );
            fields.insert(name, json!("canary-value"));
        }
    }
    // What the code calls them where they are used.
    for name in [
        "token",
        "secret",
        "password",
        "authorization",
        "api_key",
        "access_url",
        "client_secret",
        "setup_token",
        "headers",
        "headers_file",
        "seal_key",
        "secret_key",
    ] {
        assert!(is_denied_field(name), "{name} would be logged");
        fields.insert(name.to_owned(), json!("canary-value"));
    }
    fields.insert("model".to_owned(), json!("kept"));
    crate::redact::redact(&mut fields);
    assert_eq!(fields.keys().collect::<Vec<_>>(), ["model"]);
}

#[test]
fn redaction_keeps_secret_settings_out_of_standard_error_and_the_buffer() {
    let emit = || {
        tracing::warn!(
            openid_client_secret = "canary-1",
            bank_sync_key_file = "/canary-2",
            simplefin_setup_token = "canary-3",
            categorizer_api_key = "canary-4",
            receipts_s3_secret_key = "canary-5",
            tracing_headers = "authorization=canary-6",
            headers_file = "/canary-7",
            ui_rum_client_token = "canary-8",
            model = "kept",
            "a feature was set up"
        );
    };
    let records = captured(emit);
    let line = render(&records[0], Format::Json, false);
    assert!(line.contains("kept") && !line.contains("canary"), "{line}");
    let buffer = buffered(16, 64 * 1024, emit);
    let (entries, _) = buffer.search(&LogQuery::default(), 0, 10);
    let kept = serde_json::to_string(&entries[0].fields).unwrap();
    assert_eq!(kept, r#"{"model":"kept"}"#);
}

#[test]
fn the_ring_buffer_pages_from_a_seq_newest_first_one_past_the_limit() {
    let buffer = buffered(10, 64 * 1024, || {
        for n in 0..5_u64 {
            tracing::info!(n, "event");
        }
        tracing::warn!("loud");
    });
    let seqs = |query: &LogQuery, before, limit| -> Vec<u64> {
        let page = buffer.page(query, before, limit);
        page.iter().map(|entry| entry.seq).collect()
    };
    let all = LogQuery::default();
    assert_eq!(seqs(&all, None, 2), [6, 5, 4], "one past the limit");
    assert_eq!(seqs(&all, Some(5), 2), [4, 3, 2]);
    assert_eq!(seqs(&all, Some(3), 2), [2, 1]);
    assert_eq!(seqs(&all, Some(1), 2), Vec::<u64>::new());
    // A cursor newer than everything, or of a record already dropped, still finds its place.
    assert_eq!(seqs(&all, Some(99), 1), [6, 5]);
    let loud = LogQuery {
        level: Some(Level::Warn),
        ..LogQuery::default()
    };
    assert_eq!(seqs(&loud, None, 5), [6]);
    assert_eq!(seqs(&loud, Some(6), 5), Vec::<u64>::new());
}

#[test]
fn buffer_pages_oldest_first_and_ends_at_until() {
    let buffer = buffered(16, 64 * 1024, || {
        for n in 1..=5 {
            tracing::info!(n, "event");
        }
    });
    let all = LogQuery::default();
    let seqs = |query: &LogQuery, cursor, limit| -> Vec<u64> {
        let page = buffer.page_in(query, LogOrder::OldestFirst, cursor, limit);
        page.iter().map(|entry| entry.seq).collect()
    };
    assert_eq!(seqs(&all, None, 2), [1, 2, 3], "one past the limit");
    assert_eq!(seqs(&all, Some(2), 2), [3, 4, 5]);
    assert_eq!(seqs(&all, Some(5), 2), Vec::<u64>::new());
    let (oldest, total) = buffer.search_in(&all, LogOrder::OldestFirst, 1, 2);
    assert_eq!((oldest[0].seq, oldest[1].seq, total), (3, 4, 5));
    let before_now = LogQuery {
        until_ms: Some(0),
        ..LogQuery::default()
    };
    assert_eq!(seqs(&before_now, None, 5), Vec::<u64>::new());
    let until_later = LogQuery {
        until_ms: Some(i64::MAX),
        ..LogQuery::default()
    };
    assert_eq!(seqs(&until_later, None, 5).len(), 5);
}

#[test]
fn feed_queues_redacted_records_drops_when_full_and_skips_an_unfed_thread() {
    let (guard, feed) = crate::capture_feed(2);
    tracing::info!(token = "s3cret", budget_id = "b1", "first");
    crate::unfed(|| tracing::error!("the store's own trouble"));
    tracing::info!("second");
    tracing::info!("third, with the queue full");
    drop(guard);
    let queued = feed.take(10);
    let messages: Vec<&str> = queued.iter().map(|entry| entry.message.as_str()).collect();
    assert_eq!(messages, ["first", "second"]);
    assert!(!queued[0].fields.contains_key("token") && queued[0].fields.contains_key("budget_id"));
    assert_eq!((feed.take_dropped(), feed.take_dropped()), (1, 0));
    assert!(feed.take(10).is_empty());
}
