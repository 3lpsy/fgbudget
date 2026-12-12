//! What one run logs: a line that closes it, and the ids that tie its steps together.

use std::sync::Arc;

use chrono::Utc;
use fgbudget_bridge_fixtures::{FILE, Home};
use fgbudget_inbox::{Inbox, InboxSettings, Maintained};
use fgbudget_logging::{Level, LogBuffer, LogEntry, LogQuery};
use fgbudget_mail_intake::MailSummary;

use crate::line::run_unit;
use crate::{RunSummary, Services, Worker, WorkerSettings};

fn worker(home: &Home) -> Arc<Worker> {
    let settings = InboxSettings::default();
    let inbox = Inbox::new(home.db.clone(), Arc::clone(&home.budgets), None, settings);
    let services = Services {
        mail: None,
        reference: None,
        bank: None,
        inbox: Arc::new(inbox.unwrap()),
        declared: None,
        recurring: None,
    };
    Worker::new(home.db.clone(), services, WorkerSettings::default())
}

fn text<'a>(line: &'a LogEntry, field: &str) -> Option<&'a str> {
    line.fields.get(field)?.as_str()
}

#[tokio::test]
async fn lines_of_a_run_share_its_ids_and_its_last_line_counts_every_step() {
    let home = Home::new().await;
    let worker = worker(&home);
    let buffer = Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024));
    let _capture = fgbudget_logging::capture(buffer.clone());
    let run = worker.run_file(FILE, true, Utc::now());
    let summary = run_unit(FILE).run(run).await.unwrap();
    assert_eq!(summary.failed_steps, 0);

    let mut lines = buffer.search(&LogQuery::default(), 0, 10_000).0;
    lines.retain(|line| line.target.starts_with("fgbudget"));
    lines.reverse();
    let closing: Vec<&LogEntry> = lines
        .iter()
        .filter(|line| line.message == "worker run finished")
        .collect();
    let [closing] = &closing[..] else {
        panic!("one run is one closing line: {lines:?}");
    };
    assert_eq!(closing.level, Level::Info);
    assert_eq!(text(closing, "op"), Some("worker.run"));
    assert_eq!(text(closing, "budget_id"), Some(FILE));
    let run_id = text(closing, "run_id").unwrap();
    assert_eq!(run_id.len(), 16);
    assert_eq!(closing.fields["requested"], true);
    assert!(closing.fields["elapsed_ms"].is_u64());
    for count in [
        "syncs",
        "syncs_failed",
        "bank_added",
        "bank_starting_balances",
        "duplicates",
        "inbox_opened",
        "suggestions_stored",
        "model_asked",
        "model_answered",
        "model_accepted",
        "model_unusable",
        "model_truncated",
        "model_unanswered",
        "failed_steps",
    ] {
        assert!(closing.fields[count].is_u64(), "{count} is not a count");
    }
    // The budget is named one way.
    assert!(!closing.fields.contains_key("file"));

    // Each step is a unit of its own inside the run, under the run's ids.
    let steps: Vec<&LogEntry> = lines
        .iter()
        .filter(|line| line.message == "operation finished")
        .collect();
    for op in [
        "worker.bank_sync",
        "worker.mail",
        "worker.inbox",
        "worker.run",
    ] {
        let step = steps.iter().find(|line| text(line, "op") == Some(op));
        let step = step.unwrap_or_else(|| panic!("no line closes {op}: {lines:?}"));
        assert_eq!(text(step, "run_id"), Some(run_id), "{op}");
        assert_eq!(text(step, "budget_id"), Some(FILE), "{op}");
    }
}

/// The one line `summary` closes a run with.
fn closing_line(summary: &RunSummary, requested: bool) -> LogEntry {
    let buffer = Arc::new(LogBuffer::new(100, 1024 * 1024));
    let _capture = fgbudget_logging::capture(buffer.clone());
    summary.log(requested, std::time::Instant::now());
    let mut lines = buffer.search(&LogQuery::default(), 0, 100).0;
    lines.retain(|line| line.message == "worker run finished");
    assert_eq!(lines.len(), 1, "one closing line: {lines:?}");
    lines.remove(0)
}

#[test]
fn a_pass_nobody_asked_for_that_did_nothing_closes_at_debug_without_counts() {
    let idle = RunSummary {
        file_id: FILE.to_owned(),
        mail: Some(MailSummary::default()),
        ..RunSummary::default()
    };
    let quiet = closing_line(&idle, false);
    assert_eq!(quiet.level, Level::Debug);
    assert_eq!(text(&quiet, "budget_id"), Some(FILE));
    assert!(quiet.fields["elapsed_ms"].is_u64());
    assert!(!quiet.fields.contains_key("syncs"), "{quiet:?}");

    // Asked for, or with anything done, the line keeps its counts at info.
    assert_eq!(closing_line(&idle, true).level, Level::Info);
    let opened = RunSummary {
        inbox: Maintained {
            opened: 1,
            ..Maintained::default()
        },
        ..idle.clone()
    };
    let told = closing_line(&opened, false);
    assert_eq!(told.level, Level::Info);
    assert_eq!(told.fields["inbox_opened"], 1);
}
