use fgbudget_webui_model::{Features, Job, ServerStatus, ago, size_words};

/// One feature of the server and whether it is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Switch {
    pub name: &'static str,
    pub is_on: bool,
}

fn switch(name: &'static str, is_on: bool) -> Switch {
    Switch { name, is_on }
}

/// The server's features in the order the page lists them. Only on or off: what a feature
/// is set to, such as the model, is its own section's to say.
pub(crate) fn switches(features: &Features) -> Vec<Switch> {
    vec![
        switch("Background worker", features.worker),
        switch("Bank sync", features.bank_sync),
        switch("Mail", features.mail),
        switch("AI categorization", features.categorizer),
        switch("Applied without asking", features.auto_apply),
        switch("Assistant", features.assistant),
        switch("MCP", features.mcp),
        switch("Reference Data", features.reference),
        switch("Proposals", features.proposals),
        switch("Recurring payments", features.recurring),
        switch("Backups", features.backups),
        switch("Tracing", features.tracing),
        switch("Browser monitoring", features.rum),
    ]
}

/// The server's own state as `(label, value)` rows: how long it has run, the budgets it holds
/// open and how full the log behind the Logs page is.
pub(crate) fn vitals(status: &ServerStatus) -> [(&'static str, String); 3] {
    let log = &status.log_buffer;
    [
        ("Running for", duration(status.uptime_secs)),
        (
            "Budgets open",
            format!("{} of {}", status.open_budgets, status.open_budget_capacity),
        ),
        (
            "Log in memory",
            format!("{} events, {}", log.events, size_words(log.bytes)),
        ),
    ]
}

/// Whole seconds in the largest unit that fits: `12 min`, `4 hours`, `3 days`.
fn duration(seconds: u64) -> String {
    match seconds {
        0..60 => "under a minute".to_owned(),
        60..3_600 => format!("{} min", seconds / 60),
        3_600..7_200 => "1 hour".to_owned(),
        7_200..86_400 => format!("{} hours", seconds / 3_600),
        86_400..172_800 => "1 day".to_owned(),
        _ => format!("{} days", seconds / 86_400),
    }
}

/// How long until a Unix time, in the largest unit that fits: `in 8 min`, `in 3 hours`.
fn until(now: i64, then: i64) -> String {
    let seconds = (then - now).max(0);
    match seconds {
        0..60 => "in a moment".to_owned(),
        60..3_600 => format!("in {} min", seconds / 60),
        3_600..7_200 => "in 1 hour".to_owned(),
        _ => format!("in {} hours", seconds / 3_600),
    }
}

/// A background job by a name a person reads; one this page does not know keeps its own.
pub(crate) fn job_label(name: &str) -> &str {
    match name {
        "bank-sync" => "Bank sync",
        "inbox" => "Inbox upkeep",
        "schedule" => "Background pass",
        "notice-retention" => "Notification cleanup",
        "proposal-upkeep" => "Proposal cleanup",
        "record-retention" => "Old record cleanup",
        "declared" => "Declared budgets at start",
        "declared-daily" => "Declared budgets, daily",
        "bank-seed" => "Bank setup from configuration",
        "backup" => "Backup",
        "recurring" => "Recurring payments",
        "mail" => "Received mail",
        "reference-upkeep" => "Reference data cleanup",
        other => other,
    }
}

/// A job's state in words: off, or how its last run went and when the next one is due.
pub(crate) fn job_line(job: &Job, now: i64) -> String {
    if !job.enabled {
        return "Off".to_owned();
    }
    run_line(job.last_run_at, job.last_ok, job.next_run_at, now)
}

pub(crate) fn run_line(
    last_run: Option<i64>,
    last_ok: Option<bool>,
    next_run: Option<i64>,
    now: i64,
) -> String {
    let last = match (last_run, last_ok) {
        (Some(at), Some(false)) => format!("Failed {}", ago(now, at)),
        (Some(at), _) => format!("Ran {}", ago(now, at)),
        (None, _) => "Has not run yet".to_owned(),
    };
    match next_run {
        Some(at) => format!("{last}, next {}", until(now, at)),
        None => last,
    }
}
