//! The worker against a fake bank bridge on loopback, on a budget in a temporary data
//! directory. Every bank, payee and amount is invented.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FOOD, FakeBank, Home, bank_account, bank_transaction,
};
use fgbudget_config::Overrides;
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_simplefin::Limits;
use fgbudget_worker::{
    BankSeed, Declared, Job, JobResult, RunRequest, Services, Worker, WorkerError, WorkerSettings,
};

fn day(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d").to_string()
}

fn bank_sync(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    // As the server builds it: the client follows redirects by its own rule, not reqwest's.
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        http,
        Limits::default(),
        key,
        Settings::default(),
    )
    .unwrap()
}

/// A worker with bank sync and an inbox without a model.
fn assemble(home: &Home, sync: Arc<BankSync>, settings: WorkerSettings) -> Arc<Worker> {
    let inbox = Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        None,
        InboxSettings::default(),
    )
    .unwrap();
    let services = Services {
        mail: None,
        reference: None,
        bank: Some(sync),
        inbox: Arc::new(inbox),
        declared: None,
        recurring: None,
    };
    Worker::new(home.db.clone(), services, settings)
}

/// A worker over a linked bank that reports one grocery purchase made yesterday.
async fn worker(home: &Home, bank: &FakeBank, settings: WorkerSettings) -> Arc<Worker> {
    let now = Utc::now();
    let sync = bank_sync(home);
    let connection = sync.connect(FILE, &bank.token(), now).await.unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        // A week fits one request; the default 90 days would be split into two.
        sync_start: Some((now - TimeDelta::days(7)).date_naive()),
    };
    sync.link_account(FILE, &connection.id, link, now)
        .await
        .unwrap();
    let yesterday = day(now - TimeDelta::days(1));
    let purchase = bank_transaction("T-1", &yesterday, "-12.34", "Pelican Grocery");
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "88.00",
        vec![purchase],
    )]);
    assemble(home, sync, settings)
}

fn result_of(worker: &Worker, job: Job) -> Option<JobResult> {
    let status = worker.status();
    let found = status.into_iter().find(|status| status.job == job);
    found.unwrap().last_result
}

/// Waits until the budget holds `count` transactions and the inbox one item for each.
async fn settled(home: &Home, worker: &Worker, count: usize) {
    for _ in 0..200 {
        let rows = home.transactions().await.len();
        let items = worker.inbox().counts(FILE).await.unwrap().categorize as usize;
        if rows == count && items == count {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the worker did not import {count} transactions and open their items");
}

#[tokio::test]
async fn run_now_syncs_the_bank_and_opens_the_inbox_item() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;

    assert!(worker.run_now(FILE).await.unwrap());
    settled(&home, &worker, 1).await;
    assert_eq!(bank.queries().len(), 1);

    let unknown = worker.run_now("no-such-file").await;
    assert!(matches!(unknown, Err(WorkerError::NotFound)), "{unknown:?}");
}

#[tokio::test]
async fn a_second_requested_run_inside_the_gap_does_not_ask_the_bank_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    let now = Utc::now();

    let first = worker.run_file(FILE, true, now).await.unwrap();
    assert_eq!(first.syncs.len(), 1, "{first:?}");
    assert_eq!(first.syncs[0].added.len(), 1);
    assert_eq!((first.inbox.opened, first.failed_steps), (1, 0));

    let soon = worker
        .run_file(FILE, true, now + TimeDelta::seconds(60))
        .await
        .unwrap();
    assert!(soon.syncs.is_empty(), "{soon:?}");
    let scheduled = worker
        .run_file(FILE, false, now + TimeDelta::hours(1))
        .await
        .unwrap();
    assert!(scheduled.syncs.is_empty(), "{scheduled:?}");
    assert_eq!(bank.queries().len(), 1);

    let due = worker
        .run_file(FILE, false, now + TimeDelta::hours(7))
        .await
        .unwrap();
    assert_eq!(due.syncs.len(), 1, "{due:?}");
    assert!(due.syncs[0].added.is_empty());
    assert_eq!(bank.queries().len(), 2);
}

#[tokio::test]
async fn a_run_reports_a_near_duplicate_to_the_inbox_once() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    let now = Utc::now();
    home.enter(
        &day(now - TimeDelta::days(2)),
        -1100,
        Some("Pelican Grocery"),
        Some(FOOD),
    )
    .await;

    let run = worker.run_file(FILE, true, now).await.unwrap();
    assert_eq!(run.duplicates_opened, 1, "{run:?}");
    let counts = worker.inbox().counts(FILE).await.unwrap();
    assert_eq!((counts.duplicates, counts.categorize), (1, 1));
}

#[tokio::test]
async fn a_bank_that_is_down_fails_the_connection_and_the_rest_of_the_run_goes_on() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    home.enter("2026-03-05", -700, Some("Lantern Coffee"), None)
        .await;
    bank.fail(Some(502));

    let run = worker.run_file(FILE, true, Utc::now()).await.unwrap();
    assert_eq!(run.syncs.len(), 1);
    assert!(run.syncs[0].message.is_some());
    assert_eq!((run.inbox.opened, run.failed_steps), (1, 0), "{run:?}");
    let view = worker
        .bank()
        .unwrap()
        .connections(FILE)
        .await
        .unwrap()
        .remove(0);
    assert_eq!(view.state.as_str(), "failed");
}

#[tokio::test]
async fn the_scheduler_runs_on_its_own_and_stops_on_shutdown() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let settings = WorkerSettings {
        poll_interval: Duration::from_millis(50),
        jitter: Duration::ZERO,
        ..WorkerSettings::default()
    };
    let worker = worker(&home, &bank, settings).await;

    let handle = worker.start();
    settled(&home, &worker, 1).await;
    for status in worker.status() {
        let is_on = matches!(
            status.job,
            Job::Schedule | Job::BankSync | Job::Inbox | Job::Prune
        );
        assert_eq!(status.enabled, is_on, "{status:?}");
        assert_eq!(status.next_run.is_some(), is_on, "{status:?}");
    }
    assert_eq!(result_of(&worker, Job::BankSync), Some(JobResult::Ok));
    tokio::time::timeout(Duration::from_secs(10), handle.shutdown())
        .await
        .unwrap();
    assert!(worker.status().iter().all(|job| !job.enabled));
    let asked = bank.queries().len();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(bank.queries().len(), asked);
    assert_eq!(asked, 1);
}

fn loaded(env: &[(&str, &str)]) -> fgbudget_config::Config {
    let env: HashMap<&str, &str> = env.iter().copied().collect();
    fgbudget_config::load(Overrides::default(), |key| {
        env.get(key).map(|value| (*value).to_owned())
    })
    .unwrap()
}

#[tokio::test]
async fn from_config_with_nothing_switched_on_builds_only_an_empty_inbox() {
    let home = Home::new().await;
    let config = loaded(&[]);
    assert!(!config.bridge.worker.enabled);
    let worker = Worker::from_config(
        &config,
        home.db.clone(),
        Arc::clone(&home.budgets),
        Arc::default(),
    )
    .unwrap();
    assert!(worker.bank().is_none());
    assert!(worker.apply_declared(Utc::now()).await.is_none());
    let status = worker.status();
    assert_eq!(status.len(), Job::ALL.len());
    assert_eq!(status.len(), 9);
    assert!(
        status
            .iter()
            .all(|job| !job.enabled && job.last_run.is_none())
    );
    assert_eq!(worker.inbox().counts(FILE).await.unwrap().total, 0);
}

#[tokio::test]
async fn from_config_reads_the_key_file_and_refuses_a_bad_one_without_repeating_it() {
    let home = Home::new().await;
    let dir = tempfile::tempdir().unwrap();
    let good = dir.path().join("bank.key");
    std::fs::write(&good, format!("{}\n", "5a".repeat(32))).unwrap();
    let on = ("FGBUDGET_BANK_SYNC_ENABLED", "true");
    let key_alone = loaded(&[("FGBUDGET_BANK_SYNC_KEY_FILE", good.to_str().unwrap())]);
    let off = Worker::from_config(
        &key_alone,
        home.db.clone(),
        Arc::clone(&home.budgets),
        Arc::default(),
    );
    assert!(off.unwrap().bank().is_none());
    let config = loaded(&[on, ("FGBUDGET_BANK_SYNC_KEY_FILE", good.to_str().unwrap())]);
    let worker = Worker::from_config(
        &config,
        home.db.clone(),
        Arc::clone(&home.budgets),
        Arc::default(),
    )
    .unwrap();
    assert!(worker.bank().is_some());

    let bad = dir.path().join("bad.key");
    std::fs::write(&bad, "not-a-key-0123456789").unwrap();
    let config = loaded(&[on, ("FGBUDGET_BANK_SYNC_KEY_FILE", bad.to_str().unwrap())]);
    let Err(error) = Worker::from_config(
        &config,
        home.db.clone(),
        Arc::clone(&home.budgets),
        Arc::default(),
    ) else {
        panic!("a malformed key was accepted");
    };
    assert!(!error.to_string().contains("not-a-key"), "{error}");
}

/// A worker whose settings seed FILE from a token file and two links, one of them to a
/// budget account that does not exist.
async fn seeded(home: &Home, bank: &FakeBank, dir: &tempfile::TempDir) -> Arc<Worker> {
    let token_file = dir.path().join("setup-token");
    std::fs::write(&token_file, format!("{}\n", bank.token())).unwrap();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "88.00",
        Vec::new(),
    )]);
    let pair = |bank: &str, budget: &str| (bank.to_owned(), budget.to_owned());
    let settings = WorkerSettings {
        seed: BankSeed {
            budget: Some(FILE.to_owned()),
            setup_token_file: Some(token_file),
            links: vec![
                pair("Everyday Checking", "Checking"),
                pair("ACT-9", "Nowhere"),
            ],
        },
        ..WorkerSettings::default()
    };
    assemble(home, bank_sync(home), settings)
}

#[tokio::test]
async fn seeding_claims_the_token_once_and_links_what_exists() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let dir = tempfile::tempdir().unwrap();
    let worker = seeded(&home, &bank, &dir).await;
    let now = Utc::now();

    worker.seed_bank(now).await;
    assert_eq!(result_of(&worker, Job::BankSeed), Some(JobResult::Ok));
    let connections = worker.bank().unwrap().connections(FILE).await.unwrap();
    assert_eq!(connections.len(), 1);
    let links = &connections[0].links;
    assert_eq!(links.len(), 1, "{links:?}");
    assert_eq!(
        (links[0].external_id.as_str(), links[0].account_id.as_str()),
        ("ACT-1", ACCOUNT)
    );
    assert_eq!(bank.queries().len(), 1);

    // A second start finds the connection and the link: no claim and no request.
    worker.seed_bank(now).await;
    assert_eq!(result_of(&worker, Job::BankSeed), Some(JobResult::Ok));
    assert_eq!(
        worker
            .bank()
            .unwrap()
            .connections(FILE)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(bank.queries().len(), 1);
}

#[tokio::test]
async fn a_refused_token_is_reported_and_never_sent_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let dir = tempfile::tempdir().unwrap();
    let worker = seeded(&home, &bank, &dir).await;
    let now = Utc::now();
    // Somebody claimed the token already and the connection is gone.
    let sync = worker.bank().unwrap();
    let spent = sync.connect(FILE, &bank.token(), now).await.unwrap();
    sync.disconnect(FILE, &spent.id).await.unwrap();

    worker.seed_bank(now).await;
    let Some(JobResult::Failed(reason)) = result_of(&worker, Job::BankSeed) else {
        panic!("a refused token was not reported");
    };
    assert!(!reason.contains(&bank.token()), "{reason}");
    assert!(sync.connections(FILE).await.unwrap().is_empty());

    // The bridge would take a claim again, and the token that was tried is still not sent.
    bank.renew_token();
    worker.seed_bank(now).await;
    assert!(sync.connections(FILE).await.unwrap().is_empty());
    assert_eq!(result_of(&worker, Job::BankSeed), Some(JobResult::Ok));
}

#[tokio::test]
async fn the_declared_budgets_get_a_new_months_amounts_without_a_restart() {
    let data = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let budgets = Arc::new(fgbudget_open_budgets::Registry::new(
        data.path(),
        db.clone(),
    ));
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let inbox = Inbox::new(
        db.clone(),
        Arc::clone(&budgets),
        None,
        InboxSettings::default(),
    );
    let services = Services {
        mail: None,
        reference: None,
        bank: None,
        inbox: Arc::new(inbox.unwrap()),
        declared: Some(Declared {
            budgets,
            dir: examples.join("declared"),
            amounts_file: Some(examples.join("declared-amounts.toml")),
            people_file: None,
            data_dir: data.path().to_owned(),
        }),
        recurring: None,
    };
    let worker = Worker::new(db, services, WorkerSettings::default());
    let march = fgbudget_bridge_fixtures::at("2026-03-05");
    let april = fgbudget_bridge_fixtures::at("2026-04-01");

    let first = worker.apply_declared(march).await.unwrap().unwrap();
    assert!(first > 0);
    assert_eq!(worker.apply_declared(march).await.unwrap().unwrap(), 0);
    // April's amounts are not there until a run happens in April.
    let rollover = worker.apply_declared(april).await.unwrap().unwrap();
    assert!(rollover > 0 && rollover < first, "{rollover} of {first}");
    assert_eq!(worker.apply_declared(april).await.unwrap().unwrap(), 0);
}

#[tokio::test]
async fn request_run_starts_once_then_says_how_long_until_the_bank_may_be_asked() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    let features = worker.features();
    assert!(features.bank_sync && !features.worker);
    assert!(!features.categorizer && features.model.is_none());

    let first = worker.request_run(FILE, Utc::now()).await.unwrap();
    assert_eq!(first, RunRequest::Started);
    settled(&home, &worker, 1).await;
    let mut again = RunRequest::Running;
    for _ in 0..200 {
        again = worker.request_run(FILE, Utc::now()).await.unwrap();
        if again != RunRequest::Running {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let RunRequest::Waiting(wait) = again else {
        panic!("inside the gap nothing starts: {again:?}");
    };
    assert!(wait > Duration::from_secs(800) && wait <= Duration::from_secs(900));
    assert_eq!(bank.queries().len(), 1);

    // The file remembers its own steps: the two this worker is set up for, both done well.
    let status = worker.file_status(FILE);
    assert!(!status.running);
    let steps: Vec<_> = status.jobs.iter().map(|step| step.job).collect();
    assert_eq!(steps, [Job::BankSync, Job::Inbox]);
    for step in &status.jobs {
        assert_eq!(step.last_ok, Some(true), "{:?}", step.job);
        assert!(step.last_run.is_some() && step.next_run.is_none());
    }
    // A file that never ran has the same steps and nothing to say of them.
    let never = worker.file_status("no-such-file");
    assert!(never.jobs.iter().all(|step| step.last_ok.is_none()));
    assert_eq!(never.jobs.len(), 2);

    let unknown = worker.request_run("no-such-file", Utc::now()).await;
    assert!(matches!(unknown, Err(WorkerError::NotFound)), "{unknown:?}");
}

/// The feed's rows with this code, oldest first.
async fn notices_of(home: &Home, code: &str) -> Vec<fgbudget_orm::notice::Model> {
    use sea_orm::EntityTrait;
    let rows = fgbudget_orm::notice::Entity::find().all(&home.db).await;
    let mut rows: Vec<_> = rows
        .unwrap()
        .into_iter()
        .filter(|row| row.code == code)
        .collect();
    rows.sort_by_key(|row| row.id);
    rows
}

#[tokio::test]
async fn standing_a_connection_that_fails_is_one_notice_until_it_works_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    let code = fgbudget_notices::codes::BANK_CONNECTION_FAILED;
    let start = Utc::now();
    let hours = |count: i64| start + TimeDelta::hours(count);

    bank.fail(Some(502));
    worker.run_file(FILE, true, start).await.unwrap();
    let filed = notices_of(&home, code).await;
    assert_eq!(filed.len(), 1, "{filed:?}");
    assert_eq!((filed[0].count, filed[0].dismissed_at), (1, None));
    assert_eq!(filed[0].file_id.as_deref(), Some(FILE));
    assert_eq!(filed[0].severity, "error");

    // Still down an hour later: the same notice, not a second report.
    worker.run_file(FILE, true, hours(1)).await.unwrap();
    let standing = notices_of(&home, code).await;
    assert_eq!((standing.len(), standing[0].count), (1, 1), "{standing:?}");

    // It works again: the notice leaves the feed by itself.
    bank.fail(None);
    worker.run_file(FILE, true, hours(2)).await.unwrap();
    let healed = notices_of(&home, code).await;
    assert_eq!(healed.len(), 1);
    assert!(healed[0].dismissed_at.is_some(), "{healed:?}");

    // Down once more is a new notice.
    bank.fail(Some(502));
    worker.run_file(FILE, true, hours(3)).await.unwrap();
    let again = notices_of(&home, code).await;
    assert_eq!(again.len(), 2, "{again:?}");
    assert_eq!((again[1].count, again[1].dismissed_at), (1, None));
}

#[tokio::test]
async fn standing_a_refused_access_url_asks_for_a_reconnect_once() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    let code = fgbudget_notices::codes::BANK_NEEDS_RECONNECT;
    let start = Utc::now();

    bank.fail(Some(403));
    worker.run_file(FILE, true, start).await.unwrap();
    // The connection is not asked again, and later passes do not report it again.
    worker
        .run_file(FILE, true, start + TimeDelta::hours(1))
        .await
        .unwrap();
    worker
        .run_file(FILE, false, start + TimeDelta::hours(8))
        .await
        .unwrap();
    let filed = notices_of(&home, code).await;
    assert_eq!(filed.len(), 1, "{filed:?}");
    assert_eq!((filed[0].count, filed[0].dismissed_at), (1, None));
    assert_eq!(filed[0].severity, "warning");
    let failed = fgbudget_notices::codes::BANK_CONNECTION_FAILED;
    assert!(notices_of(&home, failed).await.is_empty());
}

#[tokio::test]
async fn standing_a_refused_setup_token_is_one_notice_until_the_budget_has_a_connection() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let dir = tempfile::tempdir().unwrap();
    let worker = seeded(&home, &bank, &dir).await;
    let code = fgbudget_notices::codes::BANK_SETUP_TOKEN_REFUSED;
    let now = Utc::now();
    // Somebody claimed the token already and the connection is gone.
    let sync = worker.bank().unwrap();
    let spent = sync.connect(FILE, &bank.token(), now).await.unwrap();
    sync.disconnect(FILE, &spent.id).await.unwrap();

    worker.seed_bank(now).await;
    let filed = notices_of(&home, code).await;
    assert_eq!(filed.len(), 1, "{filed:?}");
    assert_eq!(filed[0].file_id.as_deref(), Some(FILE));
    let text = format!("{} {:?}", filed[0].message, filed[0].detail);
    assert!(!text.contains(&bank.token()), "{text}");

    // The next start finds the token already tried: the same notice stands.
    worker.seed_bank(now).await;
    let standing = notices_of(&home, code).await;
    assert_eq!(standing.len(), 1, "{standing:?}");
    assert_eq!(standing[0].dismissed_at, None);
    // The refusal is this notice alone, not also the general seeding failure.
    tokio::time::sleep(Duration::from_millis(200)).await;
    let general = fgbudget_notices::codes::BANK_SEED_FAILED;
    assert!(notices_of(&home, general).await.is_empty());

    // A person connects the bank: the next run takes the notice out.
    bank.renew_token();
    sync.connect(FILE, &bank.token(), now).await.unwrap();
    worker.run_file(FILE, false, now).await.unwrap();
    let after = notices_of(&home, code).await;
    assert_eq!(after.len(), 1);
    assert!(after[0].dismissed_at.is_some(), "{after:?}");
}

#[tokio::test]
async fn standing_a_restart_does_not_file_a_bad_connection_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let first = worker(&home, &bank, WorkerSettings::default()).await;
    let code = fgbudget_notices::codes::BANK_CONNECTION_FAILED;
    let start = Utc::now();

    bank.fail(Some(502));
    first.run_file(FILE, true, start).await.unwrap();
    assert_eq!(notices_of(&home, code).await.len(), 1);

    // A new process over the same database remembers nothing; the open notice stands.
    let restarted = assemble(&home, bank_sync(&home), WorkerSettings::default());
    restarted
        .run_file(FILE, true, start + TimeDelta::hours(1))
        .await
        .unwrap();
    let standing = notices_of(&home, code).await;
    assert_eq!(standing.len(), 1, "{standing:?}");
    assert_eq!((standing[0].count, standing[0].dismissed_at), (1, None));

    // It still leaves the feed when the bank answers again.
    bank.fail(None);
    restarted
        .run_file(FILE, true, start + TimeDelta::hours(2))
        .await
        .unwrap();
    let healed = notices_of(&home, code).await;
    assert_eq!(healed.len(), 1, "{healed:?}");
    assert!(healed[0].dismissed_at.is_some(), "{healed:?}");
}

#[tokio::test]
async fn standing_a_refused_redirect_is_its_own_notice_with_the_host() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = worker(&home, &bank, WorkerSettings::default()).await;
    let refused = fgbudget_notices::codes::BANK_REDIRECT_REFUSED;
    let failed = fgbudget_notices::codes::BANK_CONNECTION_FAILED;
    let start = Utc::now();
    let hours = |count: i64| start + TimeDelta::hours(count);

    bank.send_elsewhere(true);
    worker.run_file(FILE, true, start).await.unwrap();
    let filed = notices_of(&home, refused).await;
    assert_eq!(filed.len(), 1, "{filed:?}");
    assert_eq!(filed[0].severity, "error");
    let detail = filed[0].detail.as_deref().unwrap();
    let detail: serde_json::Value = serde_json::from_str(detail).unwrap();
    assert_eq!(detail["host"], "elsewhere.example.test");
    assert!(detail["connection_id"].is_string(), "{detail}");
    // An admin tells it from an outage: it is not filed as one too.
    assert!(notices_of(&home, failed).await.is_empty());

    // Down for another reason: the outage is filed and the refusal goes.
    bank.send_elsewhere(false);
    bank.fail(Some(502));
    worker.run_file(FILE, true, hours(1)).await.unwrap();
    assert_eq!(notices_of(&home, failed).await.len(), 1);
    let gone = notices_of(&home, refused).await;
    assert!(gone[0].dismissed_at.is_some(), "{gone:?}");

    // It works again: neither stands.
    bank.fail(None);
    worker.run_file(FILE, true, hours(2)).await.unwrap();
    let healed = notices_of(&home, failed).await;
    assert!(healed[0].dismissed_at.is_some(), "{healed:?}");
}

async fn changed_failure_after_restart(is_redirect_first: bool, is_unread_first: bool) {
    use fgbudget_notices::codes::{BANK_CONNECTION_FAILED, BANK_REDIRECT_REFUSED};

    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let first = worker(&home, &bank, WorkerSettings::default()).await;
    let start = Utc::now();
    bank.send_elsewhere(is_redirect_first);
    bank.fail((!is_redirect_first).then_some(502));
    first.run_file(FILE, true, start).await.unwrap();
    let (old, new) = if is_redirect_first {
        (BANK_REDIRECT_REFUSED, BANK_CONNECTION_FAILED)
    } else {
        (BANK_CONNECTION_FAILED, BANK_REDIRECT_REFUSED)
    };
    assert_eq!(notices_of(&home, old).await.len(), 1);

    let restarted = assemble(&home, bank_sync(&home), WorkerSettings::default());
    if is_unread_first {
        // The manual gap skips the bank before a new failure reason is available.
        for seconds in [1, 2] {
            restarted
                .run_file(FILE, true, start + TimeDelta::seconds(seconds))
                .await
                .unwrap();
        }
        let kept = notices_of(&home, old).await;
        assert_eq!(
            (kept.len(), kept[0].count, kept[0].dismissed_at),
            (1, 1, None)
        );
        assert!(notices_of(&home, new).await.is_empty());
    }
    bank.send_elsewhere(!is_redirect_first);
    bank.fail(is_redirect_first.then_some(502));
    for hours in [1, 2] {
        restarted
            .run_file(FILE, true, start + TimeDelta::hours(hours))
            .await
            .unwrap();
        let replacement = notices_of(&home, new).await;
        assert_eq!(
            (
                replacement.len(),
                replacement[0].count,
                replacement[0].dismissed_at
            ),
            (1, 1, None)
        );
        assert!(notices_of(&home, old).await[0].dismissed_at.is_some());
    }
}

#[tokio::test]
async fn standing_changed_failures_after_restart_replace_the_old_notice() {
    for is_redirect_first in [true, false] {
        for is_unread_first in [false, true] {
            changed_failure_after_restart(is_redirect_first, is_unread_first).await;
        }
    }
}
