//! The worker when a bank's data at the bridge stops refreshing: one standing notice that
//! blames the feed, gone when the data is fresh again. Every bank is invented.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, bank_account};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_notices::codes;
use fgbudget_orm::notice;
use fgbudget_simplefin::Limits;
use fgbudget_worker::{Services, Worker, WorkerSettings};
use sea_orm::EntityTrait;

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(Utc::now().timestamp(), 0).unwrap()
}

fn assemble(home: &Home) -> Arc<Worker> {
    let sync = BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        SealKey::from_hex(&"5a".repeat(32)).unwrap(),
        Settings::default(),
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
    Worker::new(home.db.clone(), services, WorkerSettings::default())
}

async fn filed(home: &Home) -> Vec<notice::Model> {
    let rows = notice::Entity::find().all(&home.db).await.unwrap();
    let code = codes::BANK_FEED_BEHIND;
    rows.into_iter().filter(|row| row.code == code).collect()
}

#[tokio::test]
async fn feed_behind_is_one_standing_notice_until_the_data_is_fresh_again() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let worker = assemble(&home);
    let start = now();
    let sync = worker.bank().unwrap();
    let connection = sync.connect(FILE, &bank.token(), start).await.unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some((start - TimeDelta::days(7)).date_naive()),
    };
    sync.link_account(FILE, &connection.id, link, start)
        .await
        .unwrap();

    // The bridge answers with data it last refreshed six days ago, twice.
    let mut frozen = bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new());
    frozen["balance-date"] = (start - TimeDelta::days(6)).timestamp().into();
    bank.set_accounts(vec![frozen]);
    for hour in 0..2 {
        let at = start + TimeDelta::hours(hour);
        let run = worker.run_file(FILE, true, at).await.unwrap();
        assert_eq!((run.syncs.len(), run.failed_steps), (1, 0), "{run:?}");
    }
    let behind = filed(&home).await;
    assert_eq!(behind.len(), 1, "{behind:?}");
    assert_eq!((behind[0].count, behind[0].severity.as_str()), (1, "info"));
    assert!(behind[0].message.contains("Everyday Checking"));
    assert!(
        behind[0]
            .message
            .contains("nothing is wrong with the budget")
    );
    assert!(behind[0].detail.as_deref().unwrap().contains(ACCOUNT));
    assert!(behind[0].dismissed_at.is_none());

    // The bridge catches up: the notice leaves the feed.
    let fresh = bank_account("ACT-1", "Everyday Checking", "88.00", Vec::new());
    bank.set_accounts(vec![fresh]);
    let at = start + TimeDelta::hours(2);
    worker.run_file(FILE, true, at).await.unwrap();
    let gone = filed(&home).await;
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert!(gone[0].dismissed_at.is_some());
}
