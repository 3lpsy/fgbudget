//! The worker's daily delete of old records, on invented rows in a temporary data directory.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_bridge_fixtures::{FILE, Home};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_mail_intake::{Mail, MailSettings};
use fgbudget_orm::inbox_item::Kind;
use fgbudget_queries::{NewInboxItem, find_inbox_finding, open_inbox_item, resolve_inbox_item};
use fgbudget_worker::{Pruned, Services, Worker, WorkerSettings};

fn worker(home: &Home, records_max_age_days: u32) -> Arc<Worker> {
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
        bank: None,
        inbox: Arc::new(inbox),
        declared: None,
        recurring: None,
    };
    let settings = WorkerSettings {
        records_max_age_days,
        ..WorkerSettings::default()
    };
    Worker::new(home.db.clone(), services, settings)
}

/// An inbox item about one invented transaction, answered at `answered` when given.
async fn item(
    home: &Home,
    transaction: &str,
    opened: DateTime<Utc>,
    answered: Option<DateTime<Utc>>,
) {
    let new = NewInboxItem {
        file_id: FILE.to_owned(),
        kind: Kind::Categorize,
        transaction_id: transaction.to_owned(),
        other_id: String::new(),
        payload: "{}".to_owned(),
    };
    let stored = open_inbox_item(&home.db, new, opened)
        .await
        .unwrap()
        .unwrap();
    if let Some(at) = answered {
        assert!(
            resolve_inbox_item(&home.db, stored, "categorize", at)
                .await
                .unwrap()
        );
    }
}

async fn has_item(home: &Home, transaction: &str) -> bool {
    let found = find_inbox_finding(&home.db, FILE, Kind::Categorize, transaction, "").await;
    found.unwrap().is_some()
}

#[tokio::test]
async fn prune_deletes_only_old_answered_items() {
    let home = Home::new().await;
    let now = Utc::now();
    let old = now - TimeDelta::days(401);
    let recent = now - TimeDelta::days(399);

    item(&home, "answered-long-ago", old, Some(old)).await;
    item(&home, "answered-lately", old, Some(recent)).await;
    item(&home, "still-open", old, None).await;

    let worker = worker(&home, 400);
    let pruned = worker.prune_records(now).await.unwrap();
    assert_eq!(
        pruned,
        Pruned {
            inbox_items: 1,
            merges: 0,
            mail: 0,
        }
    );
    assert!(!has_item(&home, "answered-long-ago").await);
    assert!(has_item(&home, "answered-lately").await);
    assert!(has_item(&home, "still-open").await);
    // Nothing is left to do, and a shorter age takes the next ones.
    assert_eq!(worker.prune_records(now).await.unwrap(), Pruned::default());
    let pruned = self::worker(&home, 30).prune_records(now).await.unwrap();
    assert_eq!(
        pruned,
        Pruned {
            inbox_items: 1,
            merges: 0,
            mail: 0,
        }
    );
}

#[tokio::test]
async fn prune_removes_old_mail_text_while_mail_is_off() {
    let home = Home::new().await;
    let now = Utc::now();
    let settings = MailSettings::new(7, 0).unwrap();
    let budgets = Arc::clone(&home.budgets);
    let (mail, _) = Mail::new(home.db.clone(), budgets, settings, None, None);
    for days in [91, 89] {
        let pasted = ("Receipt", Some("hello@cornercafe.test"), "Total 4.50");
        let when = now - TimeDelta::days(days);
        mail.paste(FILE, pasted, when).await.unwrap();
    }
    // The worker has no mail service, and the text past 90 days still goes.
    let pruned = worker(&home, 400).prune_records(now).await.unwrap();
    assert_eq!(pruned.mail, 1);
}
