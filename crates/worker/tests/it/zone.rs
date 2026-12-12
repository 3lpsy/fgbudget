//! The worker's days at a moment that is one day in UTC and another in the server's zone.

use std::sync::Arc;

use chrono::{TimeZone, Utc};
use fgbudget_config::Tz;
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_worker::{Declared, Services, Worker, WorkerSettings};

/// A worker over the example declarations on an empty server, taking its days in `timezone`.
async fn declared_worker(data: &std::path::Path, timezone: Tz) -> Arc<Worker> {
    let db = fgbudget_migrations::connect(&data.join("server.db"))
        .await
        .unwrap();
    let budgets = Arc::new(fgbudget_open_budgets::Registry::new(data, db.clone()));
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
            data_dir: data.to_owned(),
        }),
        recurring: None,
    };
    let settings = WorkerSettings {
        timezone,
        ..WorkerSettings::default()
    };
    Worker::new(db, services, settings)
}

#[tokio::test]
async fn zone_declared_amounts_are_set_for_the_month_it_is_in_the_configured_zone() {
    let march = Utc.with_ymd_and_hms(2026, 3, 5, 12, 0, 0).unwrap();
    // 04:30 UTC on April 1 is 23:30 on March 31 in Chicago, on summer time by then.
    let late = Utc.with_ymd_and_hms(2026, 4, 1, 4, 30, 0).unwrap();
    let morning = Utc.with_ymd_and_hms(2026, 4, 1, 12, 0, 0).unwrap();

    let data = tempfile::tempdir().unwrap();
    let chicago = declared_worker(data.path(), Tz::America__Chicago).await;
    assert!(chicago.apply_declared(march).await.unwrap().unwrap() > 0);
    // Still March in Chicago: nothing new to set.
    assert_eq!(chicago.apply_declared(late).await.unwrap().unwrap(), 0);
    assert!(chicago.apply_declared(morning).await.unwrap().unwrap() > 0);

    // A UTC server is in April at that same moment.
    let data = tempfile::tempdir().unwrap();
    let utc = declared_worker(data.path(), Tz::UTC).await;
    assert!(utc.apply_declared(march).await.unwrap().unwrap() > 0);
    assert!(utc.apply_declared(late).await.unwrap().unwrap() > 0);
    assert_eq!(utc.apply_declared(morning).await.unwrap().unwrap(), 0);
}
