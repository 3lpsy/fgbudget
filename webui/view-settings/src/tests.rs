use fgbudget_webui_model::ApiKey;

use crate::words::{key_line, key_name_problem, live_keys};

fn key(id: i64, created_at: i64, last_used_at: Option<i64>, revoked_at: Option<i64>) -> ApiKey {
    ApiKey {
        id,
        name: format!("key {id}"),
        prefix: "fgb_abcd".into(),
        read_only: true,
        created_at,
        last_used_at,
        revoked_at,
    }
}

#[test]
fn keys_list_newest_first_without_the_revoked_and_say_when_they_were_used() {
    let keys = [
        key(1, 100, Some(86_400), None),
        key(2, 200, None, Some(300)),
        key(3, 300, None, None),
    ];
    let live = live_keys(&keys);
    assert_eq!(live.iter().map(|key| key.id).collect::<Vec<_>>(), [3, 1]);
    let now = 86_400 * 3;
    assert_eq!(key_line(&keys[0], now), "Made 2 days ago, used 2 days ago");
    assert_eq!(key_line(&keys[2], now), "Made 2 days ago, never used");
}

#[test]
fn a_key_needs_a_short_name() {
    assert!(key_name_problem("  ").is_some());
    assert!(key_name_problem(&"x".repeat(65)).is_some());
    assert_eq!(key_name_problem("Laptop script"), None);
}

fn shown(features: &fgbudget_webui_model::Features) -> Vec<(&'static str, bool)> {
    let switches = crate::server_words::switches(features).into_iter();
    switches.map(|switch| (switch.name, switch.is_on)).collect()
}

#[test]
fn the_server_section_says_on_or_off_for_each_feature_the_server_names() {
    let features = fgbudget_webui_model::Features {
        worker: true,
        categorizer: true,
        mail: true,
        ..Default::default()
    };
    assert_eq!(
        shown(&features),
        [
            ("Background worker", true),
            ("Bank sync", false),
            ("Mail", true),
            ("AI categorization", true),
            ("Applied without asking", false),
            ("Assistant", false),
            ("MCP", false),
            ("Reference Data", false),
            ("Proposals", false),
            ("Recurring payments", false),
            ("Backups", false),
            ("Tracing", false),
            ("Browser monitoring", false),
        ]
    );
}

#[test]
fn the_server_section_says_how_long_it_has_run_and_what_it_holds() {
    let mut status = fgbudget_webui_model::ServerStatus {
        open_budgets: 1,
        open_budget_capacity: 16,
        uptime_secs: 3 * 86_400 + 4 * 3_600,
        log_buffer: fgbudget_webui_model::LogBufferUse {
            events: 5,
            bytes: 1_840,
        },
        ..Default::default()
    };
    let rows = crate::server_words::vitals(&status).map(|(_, value)| value);
    assert_eq!(rows, ["3 days", "1 of 16", "5 events, 1 KB"]);
    status.uptime_secs = 7_300;
    assert_eq!(crate::server_words::vitals(&status)[0].1, "2 hours");
}

#[test]
fn a_job_says_how_its_last_run_went_and_when_the_next_is_due() {
    let mut job = fgbudget_webui_model::Job {
        name: "bank-sync".into(),
        enabled: true,
        running: false,
        last_run_at: Some(1_000),
        last_ok: Some(false),
        next_run_at: Some(1_600 + 2_880),
    };
    let line = crate::server_words::job_line;
    assert_eq!(line(&job, 1_600), "Failed 10 min ago, next in 48 min");
    job.last_ok = Some(true);
    job.next_run_at = None;
    assert_eq!(line(&job, 1_600), "Ran 10 min ago");
    job.last_run_at = None;
    assert_eq!(line(&job, 1_600), "Has not run yet");
    job.enabled = false;
    assert_eq!(line(&job, 1_600), "Off");
}

#[test]
fn a_job_is_named_for_a_person_and_an_unknown_one_keeps_its_name() {
    let label = crate::server_words::job_label;
    assert_eq!(label("bank-sync"), "Bank sync");
    assert_eq!(label("notice-retention"), "Notification cleanup");
    assert_eq!(label("proposal-upkeep"), "Proposal cleanup");
    assert_eq!(label("mail"), "Received mail");
    assert_eq!(label("reference-upkeep"), "Reference data cleanup");
    assert_eq!(label("something-new"), "something-new");
}
