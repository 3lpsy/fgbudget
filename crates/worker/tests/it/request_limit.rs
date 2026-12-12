//! The worker when a bank connection has used its day of requests to the bridge: the
//! connection is skipped, nothing fails, and the feed gets one notice. Every bank is invented.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, bank_account};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_notices::codes;
use fgbudget_orm::notice;
use fgbudget_simplefin::Limits;
use fgbudget_worker::{BankSeed, Job, JobResult, RunRequest, Services, Worker, WorkerSettings};
use sea_orm::EntityTrait;

/// Now, to the second: what the database gives back compares equal.
fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(Utc::now().timestamp(), 0).unwrap()
}

/// A worker whose bank sync allows `daily` requests a day per connection, the claim that
/// links the bank among them.
fn assemble(home: &Home, settings: WorkerSettings, daily: u32) -> Arc<Worker> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let limits = Limits {
        max_windows: 2,
        ..Limits::default()
    };
    let allowed = Settings {
        max_daily_requests: daily,
        ..Settings::default()
    };
    let http = reqwest::Client::new();
    let sync = BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        http,
        limits,
        key,
        allowed,
    );
    let inbox = Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        None,
        InboxSettings::default(),
    );
    let services = Services {
        mail: None,
        reference: None,
        bank: Some(sync.unwrap()),
        inbox: Arc::new(inbox.unwrap()),
        declared: None,
        recurring: None,
    };
    Worker::new(home.db.clone(), services, settings)
}

fn result_of(worker: &Worker, job: Job) -> Option<JobResult> {
    let status = worker.status();
    let found = status.into_iter().find(|status| status.job == job);
    found.unwrap().last_result
}

/// The feed once the worker's background report has landed: it must hold exactly one notice.
async fn the_one_notice(home: &Home) -> notice::Model {
    for _ in 0..200 {
        let mut rows = notice::Entity::find().all(&home.db).await.unwrap();
        if rows.len() == 1 {
            return rows.remove(0);
        }
        assert!(rows.len() < 2, "more than one notice was filed: {rows:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("no notice was filed for the request limit");
}

#[tokio::test]
async fn request_limit_the_pass_skips_the_connection_without_a_failed_step_and_files_one_notice() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    // The claim and two syncs.
    let worker = assemble(&home, WorkerSettings::default(), 3);
    let start = now();
    let sync = worker.bank().unwrap();
    let connection = sync.connect(FILE, &bank.token(), start).await.unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        // A week fits one request to the bridge.
        sync_start: Some((start - TimeDelta::days(7)).date_naive()),
    };
    sync.link_account(FILE, &connection.id, link, start)
        .await
        .unwrap();
    let account = bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new());
    bank.set_accounts(vec![account]);

    for hour in 0..2 {
        let at = start + TimeDelta::hours(hour);
        let run = worker.run_file(FILE, true, at).await.unwrap();
        assert_eq!((run.syncs.len(), run.failed_steps), (1, 0), "{run:?}");
    }
    assert_eq!(bank.queries().len(), 2);

    // Due again, and past its three requests of the day: skipped, twice over.
    for hour in 2..4 {
        let at = start + TimeDelta::hours(hour);
        let run = worker.run_file(FILE, true, at).await.unwrap();
        assert_eq!((run.syncs.len(), run.failed_steps), (0, 0), "{run:?}");
    }
    assert_eq!(
        bank.queries().len(),
        2,
        "a connection over its limit was asked"
    );
    assert_eq!(result_of(&worker, Job::BankSync), Some(JobResult::Ok));

    let filed = the_one_notice(&home).await;
    assert_eq!(filed.code, codes::BANK_REQUEST_LIMIT);
    assert_eq!(
        (filed.severity.as_str(), filed.source.as_str()),
        ("warning", "bank-sync")
    );
    assert_eq!(filed.file_id.as_deref(), Some(FILE));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        the_one_notice(&home).await.count,
        1,
        "one notice per skipped pass"
    );

    // "Sync now" says how long, to the second, until the first request leaves the day.
    let asked = worker.request_run(FILE, start + TimeDelta::hours(3)).await;
    assert_eq!(
        asked.unwrap(),
        RunRequest::Waiting(Duration::from_secs(21 * 3600))
    );
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.state.as_str(), "ok");
    assert_eq!(view.last_sync_at, Some(start + TimeDelta::hours(1)));
}

#[tokio::test]
async fn request_limit_seeding_leaves_its_pairs_waiting_and_the_seed_job_does_not_fail() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("setup-token");
    std::fs::write(&token_file, format!("{}\n", bank.token())).unwrap();
    let settings = WorkerSettings {
        seed: BankSeed {
            budget: Some(FILE.to_owned()),
            setup_token_file: Some(token_file),
            links: vec![("Everyday Checking".to_owned(), "Checking".to_owned())],
        },
        ..WorkerSettings::default()
    };
    // Seeding's half of four: the claim, and one listing.
    let worker = assemble(&home, settings, 4);
    let start = now();

    // The bank offers nothing yet, so the pair costs the one listing seeding may send a day.
    worker.seed_bank(start).await;
    assert_eq!(result_of(&worker, Job::BankSeed), Some(JobResult::Ok));
    assert_eq!(bank.queries().len(), 1);

    // A restart ten minutes later: the pair is still unlinked and the bridge is not asked.
    let account = bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new());
    bank.set_accounts(vec![account]);
    worker.seed_bank(start + TimeDelta::minutes(10)).await;
    assert_eq!(result_of(&worker, Job::BankSeed), Some(JobResult::Ok));
    assert_eq!(bank.queries().len(), 1, "seeding asked past its share");
    let connections = worker.bank().unwrap().connections(FILE).await.unwrap();
    assert!(connections[0].links.is_empty(), "{connections:?}");
    let filed = the_one_notice(&home).await;
    assert_eq!(filed.code, codes::BANK_REQUEST_LIMIT);
    assert_eq!(filed.file_id.as_deref(), Some(FILE));

    // A day on the request has left the window, and the pair links.
    worker.seed_bank(start + TimeDelta::hours(24)).await;
    assert_eq!(bank.queries().len(), 2);
    let connections = worker.bank().unwrap().connections(FILE).await.unwrap();
    assert_eq!(connections[0].links.len(), 1, "{connections:?}");
}
