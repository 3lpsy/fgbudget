//! The worker's recurring step on an invented budget: a series found on the first pass, no
//! second pass the same day unless asked, and one again a day on.

use std::sync::Arc;

use chrono::TimeDelta;
use fgbudget_bridge_fixtures::{FILE, Home, at};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_recurring::RecurringSettings;
use fgbudget_recurring_upkeep::Upkeep;
use fgbudget_worker::{Job, RecurringStep, Services, Worker, WorkerSettings};

fn worker(home: &Home) -> Arc<Worker> {
    let inbox = Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        None,
        InboxSettings::default(),
    )
    .unwrap();
    let settings = RecurringSettings {
        enabled: true,
        ..RecurringSettings::default()
    };
    let recurring = RecurringStep {
        upkeep: Arc::new(Upkeep::new(settings)),
        budgets: Arc::clone(&home.budgets),
    };
    let services = Services {
        mail: None,
        reference: None,
        bank: None,
        inbox: Arc::new(inbox),
        declared: None,
        recurring: Some(recurring),
    };
    Worker::new(home.db.clone(), services, WorkerSettings::default())
}

#[tokio::test]
async fn the_recurring_step_runs_once_a_day_unless_asked() {
    let home = Home::new().await;
    for day in ["2026-03-10", "2026-04-10", "2026-05-10", "2026-06-10"] {
        home.enter(day, -1299, Some("Invented Streaming"), None)
            .await;
    }
    let worker = worker(&home);
    let first = at("2026-06-15");

    let summary = worker.run_file(FILE, false, first).await.unwrap();
    assert_eq!(summary.failed_steps, 0);
    let kept = summary.recurring.expect("a first pass runs");
    assert_eq!((kept.scan.found, kept.scan.new), (1, 1), "the one series");
    let jobs = worker.file_status(FILE).jobs;
    let step = jobs.iter().find(|job| job.job == Job::Recurring).unwrap();
    assert_eq!((step.last_run, step.last_ok), (Some(first), Some(true)));

    let later = first + TimeDelta::hours(3);
    let summary = worker.run_file(FILE, false, later).await.unwrap();
    assert!(summary.recurring.is_none(), "nothing new the same day");
    let asked = worker.run_file(FILE, true, later).await.unwrap();
    let kept = asked.recurring.expect("a pass someone asked for runs");
    assert_eq!(kept.scan.new, 0, "suggested once");

    let next_day = later + TimeDelta::days(1);
    let summary = worker.run_file(FILE, false, next_day).await.unwrap();
    assert!(summary.recurring.is_some(), "a day on it runs again");
}
