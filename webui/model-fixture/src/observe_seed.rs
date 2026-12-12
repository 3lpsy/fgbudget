//! The notices and the log records a new fixture starts with: every name is made up.
use serde_json::{Map, Value, json};

use crate::seed::clock;
use fgbudget_webui_model::{LogEntry, LogLevel, Notice, NoticeSeverity};

fn notice(id: i64, severity: NoticeSeverity, source: &str, code: &str, message: &str) -> Notice {
    Notice {
        id,
        severity,
        source: source.into(),
        code: code.into(),
        message: message.into(),
        budget_id: Some("budget-home".into()),
        detail: None,
        count: 1,
        first_seen_at: clock().now - id * 5_400,
        last_seen_at: clock().now - id * 5_400,
        is_read: false,
    }
}

/// The feed a new fixture starts with, newest first: two unread, and behind them read ones
/// for every state the page draws (a second budget's copy of a failure, a long detail, a
/// code the page does not know).
pub(super) fn seed_notices() -> Vec<Notice> {
    let mut bank = notice(
        1,
        NoticeSeverity::Error,
        "bank-sync",
        "bank-sync-failed",
        "New transactions could not be fetched from a bank. It is tried again by itself; if it \
         keeps failing, reconnect the bank in Accounts.",
    );
    bank.count = 3;
    bank.first_seen_at -= 2 * 86_400;
    bank.detail = Some(json!({ "institution": "Harbor Credit Union", "status": 503 }));
    let mail = notice(
        2,
        NoticeSeverity::Warning,
        "worker",
        "mail-intake-failed",
        "Received mail could not be checked. Nothing to do: it is tried again by itself.",
    );
    let mut rebuilt = notice(
        3,
        NoticeSeverity::Info,
        "sync",
        "live-copy-rebuilt",
        "The server rebuilt its copy of this budget from its saved history. Nothing to do.",
    );
    rebuilt.is_read = true;
    let mut cabin = notice(
        4,
        NoticeSeverity::Error,
        "bank-sync",
        "bank-sync-failed",
        "New transactions could not be fetched from a bank. It is tried again by itself; if it \
         keeps failing, reconnect the bank in Accounts.",
    );
    cabin.budget_id = Some("budget-cabin".into());
    cabin.count = 2;
    cabin.first_seen_at -= 86_400;
    cabin.is_read = true;
    let mut invalid = notice(
        5,
        NoticeSeverity::Error,
        "declared",
        "declared-invalid",
        "The budget setup files on the server have 3 problems and were not applied. For the \
         person who runs the server: Details lists each file and field; fix them and restart \
         the server.",
    );
    invalid.budget_id = None;
    invalid.is_read = true;
    invalid.detail = Some(json!({
        "broken": 3,
        "problems": [
            { "file": "household.toml", "path": "category_groups[2].categories[4].name" },
            { "file": "household.toml", "path": "accounts[1].starting_balance" },
            { "file": "cabin-and-boat-shed.toml", "path": "rules[0].conditions[1].value" },
        ],
    }));
    let mut tidied = notice(
        6,
        NoticeSeverity::Info,
        "storage",
        "storage-tidied",
        "Old data was tidied up",
    );
    tidied.is_read = true;
    vec![bank, mail, rebuilt, cabin, invalid, tidied]
}

fn fields(pairs: &[(&str, Value)]) -> Map<String, Value> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

fn entry(
    seq: u64,
    level: LogLevel,
    target: &str,
    message: &str,
    request_id: Option<&str>,
    pairs: &[(&str, Value)],
) -> LogEntry {
    LogEntry {
        seq,
        at_ms: (clock().now - 600) * 1_000 + i64::try_from(seq).unwrap_or(0) * 4_250,
        level,
        target: target.into(),
        message: message.into(),
        request_id: request_id.map(str::to_owned),
        fields: fields(pairs),
    }
}

/// How many routine records lie under the fixture's last minutes: enough for three steps.
const ROUTINE: u64 = 120;

/// The quiet stretch before the last minutes: page loads, and a sync every tenth record.
fn routine(seq: u64) -> LogEntry {
    if seq.is_multiple_of(10) {
        return entry(
            seq,
            LogLevel::Info,
            "fgbudget_sync_core::apply",
            "sync applied",
            None,
            &[("messages", json!(seq % 7 + 1))],
        );
    }
    let request = format!("req-a{seq:03}");
    entry(
        seq,
        LogLevel::Debug,
        "fgbudget_router::request_log",
        "request",
        Some(request.as_str()),
        &[
            ("method", json!("GET")),
            ("route", json!("/api/v1/months/{month}")),
            ("status", json!(200)),
            ("elapsed_ms", json!(seq % 9 + 2)),
        ],
    )
}

/// A pretend server's last minutes, oldest first, after its routine stretch.
pub(super) fn recent_log() -> Vec<LogEntry> {
    let last = [
        entry(
            ROUTINE + 1,
            LogLevel::Info,
            "fgbudget_server::serve",
            "listening",
            None,
            &[("address", json!("127.0.0.1:5006"))],
        ),
        entry(
            ROUTINE + 2,
            LogLevel::Debug,
            "fgbudget_router::request_log",
            "request",
            Some("req-7f3a"),
            &[
                ("method", json!("GET")),
                ("route", json!("/api/v1/session")),
                ("status", json!(200)),
                ("elapsed_ms", json!(3)),
            ],
        ),
        entry(
            ROUTINE + 3,
            LogLevel::Info,
            "fgbudget_router::request_log",
            "request",
            Some("req-81c2"),
            &[
                ("method", json!("POST")),
                ("route", json!("/api/v1/transactions")),
                ("status", json!(201)),
                ("elapsed_ms", json!(18)),
            ],
        ),
        entry(
            ROUTINE + 4,
            LogLevel::Warn,
            "fgbudget_router::request_log",
            "slow request",
            Some("req-9d0e"),
            &[
                ("method", json!("GET")),
                ("route", json!("/api/v1/reports/spending")),
                ("elapsed_ms", json!(1_420)),
            ],
        ),
        entry(
            ROUTINE + 5,
            LogLevel::Warn,
            "fgbudget_trace_context::query",
            "slow query",
            Some("req-9d0e"),
            &[("elapsed_ms", json!(612))],
        ),
        entry(
            ROUTINE + 6,
            LogLevel::Error,
            "fgbudget_worker",
            "bank sync failed",
            None,
            &[("job", json!("bank-sync")), ("status", json!(503))],
        ),
        entry(
            ROUTINE + 7,
            LogLevel::Info,
            "fgbudget_server::observe",
            "notices pruned",
            None,
            &[("removed", json!(0))],
        ),
        entry(
            ROUTINE + 8,
            LogLevel::Info,
            "fgbudget_server::declared",
            "budget setup files read",
            None,
            &[
                (
                    "files",
                    json!("household.toml, cabin-and-boat-shed.toml, holiday-fund.toml"),
                ),
                (
                    "digest",
                    json!("3f9a1c0b7e2d4456a8c1f0e9d7b6a5c4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8"),
                ),
                ("budgets", json!(3)),
            ],
        ),
    ];
    (1..=ROUTINE).map(routine).chain(last).collect()
}
