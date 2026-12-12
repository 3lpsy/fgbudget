use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_orm::bank_connection;

use crate::WorkerSettings;
use crate::schedule::is_due;

mod lines;

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_772_720_527, 0).unwrap()
}

fn connection(last_attempt_secs_ago: Option<i64>) -> bank_connection::Model {
    bank_connection::Model {
        id: "connection-1".to_owned(),
        file_id: "file-1".to_owned(),
        provider: "simplefin".to_owned(),
        access_url_sealed: "v1:invented".to_owned(),
        institution: None,
        status: "ok".to_owned(),
        message: None,
        notices: "[]".to_owned(),
        last_sync_at: None,
        last_attempt_at: last_attempt_secs_ago.map(|secs| now() - TimeDelta::seconds(secs)),
        created_at: now(),
        updated_at: now(),
    }
}

fn settings() -> WorkerSettings {
    WorkerSettings {
        sync_interval: Duration::from_secs(21_600),
        manual_gap: Duration::from_secs(900),
        jitter: Duration::ZERO,
        ..WorkerSettings::default()
    }
}

#[test]
fn a_connection_never_tried_is_due() {
    assert!(is_due(&connection(None), &settings(), false, now()));
}

#[test]
fn the_schedule_waits_the_whole_interval_between_syncs() {
    assert!(!is_due(
        &connection(Some(21_599)),
        &settings(),
        false,
        now()
    ));
    assert!(is_due(&connection(Some(21_600)), &settings(), false, now()));
}

#[test]
fn a_requested_run_waits_only_the_manual_gap() {
    assert!(!is_due(&connection(Some(899)), &settings(), true, now()));
    assert!(is_due(&connection(Some(900)), &settings(), true, now()));
}

#[test]
fn jitter_only_ever_delays_a_scheduled_sync_and_by_less_than_its_limit() {
    let jittered = WorkerSettings {
        jitter: Duration::from_secs(600),
        ..settings()
    };
    assert!(!is_due(&connection(Some(21_599)), &jittered, false, now()));
    assert!(is_due(
        &connection(Some(21_600 + 600)),
        &jittered,
        false,
        now()
    ));
}

#[test]
fn an_attempt_stamped_in_the_future_is_not_due() {
    assert!(!is_due(&connection(Some(-60)), &settings(), false, now()));
}

mod standing {
    use std::sync::Arc;

    use fgbudget_bridge_fixtures::{FILE, Home};
    use fgbudget_inbox::{Inbox, InboxSettings, Maintained};
    use fgbudget_notices::codes;
    use fgbudget_orm::notice;
    use sea_orm::EntityTrait;

    use crate::{Services, Worker, WorkerSettings};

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

    async fn notices_of(home: &Home, code: &str) -> Vec<notice::Model> {
        let rows = notice::Entity::find().all(&home.db).await.unwrap();
        rows.into_iter().filter(|row| row.code == code).collect()
    }

    #[tokio::test]
    async fn standing_a_model_that_fails_on_many_transactions_is_one_notice_a_run() {
        let home = Home::new().await;
        let worker = worker(&home);
        let code = codes::CATEGORIZER_NOT_ANSWERING;
        let run = |answered, unanswered, unusable| Maintained {
            answered,
            unanswered,
            unusable,
            ..Maintained::default()
        };

        // Forty transactions without an answer in one run: one notice, counted once.
        worker.categorizer_checked(FILE, &run(0, 40, 0)).await;
        let filed = notices_of(&home, code).await;
        assert_eq!(filed.len(), 1, "{filed:?}");
        assert_eq!((filed[0].count, filed[0].severity.as_str()), (1, "warning"));
        assert!(filed[0].message.contains("not answering"), "{filed:?}");
        let detail = filed[0].detail.as_deref().unwrap();
        assert!(
            detail.contains("\"transactions_unanswered\":40"),
            "{detail}"
        );

        // A run with nothing to ask says nothing either way.
        worker.categorizer_checked(FILE, &run(0, 0, 0)).await;
        let quiet = notices_of(&home, code).await;
        assert_eq!((quiet[0].count, quiet[0].dismissed_at), (1, None));

        // Unusable replies are the same standing notice, in other words.
        worker.categorizer_checked(FILE, &run(1, 0, 3)).await;
        let unusable = notices_of(&home, code).await;
        assert_eq!((unusable.len(), unusable[0].count), (1, 2));
        assert!(unusable[0].message.contains("could not be used"));

        // Out of room is said as that, not as a model that cannot be reached.
        let cut = Maintained {
            truncated: 3,
            skipped: 47,
            ..Maintained::default()
        };
        worker.categorizer_checked(FILE, &cut).await;
        let truncated = notices_of(&home, code).await;
        assert_eq!((truncated.len(), truncated[0].count), (1, 3));
        assert!(truncated[0].message.contains("ran out of room"));
        assert!(!truncated[0].message.contains("not answering"));
        let detail = truncated[0].detail.as_deref().unwrap();
        assert!(detail.contains("\"transactions_truncated\":3"), "{detail}");
        assert!(detail.contains("\"transactions_skipped\":47"), "{detail}");

        // A run that got its answers takes it out of the feed.
        worker.categorizer_checked(FILE, &run(2, 0, 0)).await;
        assert!(notices_of(&home, code).await[0].dismissed_at.is_some());
    }
}

mod snapshots {
    use std::sync::Arc;
    use std::time::Duration;

    use chrono::TimeDelta;
    use fgbudget_bridge_fixtures::{Home, at};
    use fgbudget_inbox::{Inbox, InboxSettings};

    use crate::{BackupPlan, Job, JobResult, Services, Worker, WorkerSettings};

    fn worker(home: &Home, backup: Option<BackupPlan>) -> Arc<Worker> {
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
        let settings = WorkerSettings {
            backup,
            ..WorkerSettings::default()
        };
        Worker::new(home.db.clone(), services, settings)
    }

    fn snapshots(home: &Home) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(home.data_dir().join("backups")) else {
            return Vec::new();
        };
        let name = |entry: std::io::Result<std::fs::DirEntry>| entry.unwrap().file_name();
        let mut names: Vec<String> = entries
            .map(|entry| name(entry).to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[tokio::test]
    async fn snapshots_are_written_an_interval_apart_and_only_the_newest_are_kept() {
        let home = Home::new().await;
        let plan = BackupPlan {
            data_dir: home.data_dir().to_owned(),
            interval: Duration::from_secs(86_400),
            keep: 2,
        };
        let worker = worker(&home, Some(plan));
        let first = at("2026-03-10");
        let hours = |count: i64| first + TimeDelta::hours(count);

        worker.backup_due(first).await;
        assert_eq!(snapshots(&home), ["20260310T120000Z"]);
        // Every pass asks; inside the interval nothing more is written.
        worker.backup_due(hours(1)).await;
        worker.backup_due(hours(23)).await;
        assert_eq!(snapshots(&home).len(), 1);
        // A restart forgets nothing: the newest snapshot on disk is the memory.
        let restarted = self::worker(&home, worker.settings.backup.clone());
        restarted.backup_due(hours(23)).await;
        assert_eq!(snapshots(&home).len(), 1);

        restarted.backup_due(hours(24)).await;
        restarted.backup_due(hours(48)).await;
        let kept = ["20260311T120000Z", "20260312T120000Z"];
        assert_eq!(snapshots(&home), kept);
        let status = restarted.status();
        let backup = status.iter().find(|status| status.job == Job::Backup);
        assert_eq!(backup.unwrap().last_result, Some(JobResult::Ok));
    }

    #[tokio::test]
    async fn snapshots_are_not_written_and_no_directory_is_made_while_backups_are_off() {
        let home = Home::new().await;
        let worker = worker(&home, None);
        worker.backup_due(at("2026-03-10")).await;
        assert!(worker.backup_now(at("2026-03-10")).await.is_none());
        assert!(!home.data_dir().join("backups").exists());
    }
}
