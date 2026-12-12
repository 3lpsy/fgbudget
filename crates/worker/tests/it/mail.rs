//! The worker's mail step against a fake bucket on loopback, on a budget in a temporary data
//! directory. Every sender and amount is invented.

use std::sync::Arc;
use std::time::Duration;

use fgbudget_bridge_fixtures::{
    BUCKET, FILE, FakeS3, Home, KEY_ID, REGION, SECRET, SENDER, receipt_mail,
};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_mail_intake::{Inbound, Mail, MailSettings};
use fgbudget_notices::{Source, codes, is_standing};
use fgbudget_queries::{NewFile, insert_file};
use fgbudget_receipts::message::{Allowlist, SenderPolicy};
use fgbudget_receipts::store::{Credentials, Store, StoreConfig, StoreLimits};
use fgbudget_worker::{Job, JobResult, Services, Worker, WorkerSettings};

const RECEIPT: &str = "Thanks for your order.\nTotal $12.40\n";

fn mail(home: &Home, s3: &FakeS3, target: Option<&str>) -> Arc<Mail> {
    let config = StoreConfig {
        region: REGION.to_owned(),
        bucket: BUCKET.to_owned(),
        prefix: "mail/".to_owned(),
        endpoint: Some(s3.endpoint()),
        processed_prefix: None,
        rejected_prefix: None,
    };
    let credentials = Credentials::new(KEY_ID, SECRET).unwrap();
    let store = Store::new(
        reqwest::Client::new(),
        config,
        credentials,
        StoreLimits::default(),
    );
    let policy = SenderPolicy::new(Allowlist::new(&[SENDER]).unwrap());
    let inbound = Inbound {
        store: store.unwrap(),
        policy,
    };
    let settings = MailSettings::new(7, 0).unwrap();
    let budgets = Arc::clone(&home.budgets);
    let (mail, _wishes) = Mail::new(home.db.clone(), budgets, settings, Some(inbound), None);
    Arc::new(mail.with_target(target.map(str::to_owned), None))
}

fn assemble(home: &Home, mail: Arc<Mail>) -> Arc<Worker> {
    let inbox = Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        None,
        InboxSettings::default(),
    );
    let services = Services {
        bank: None,
        inbox: Arc::new(inbox.unwrap()),
        mail: Some(mail),
        reference: None,
        declared: None,
        recurring: None,
    };
    Worker::new(home.db.clone(), services, WorkerSettings::default())
}

fn mail_result(worker: &Worker) -> Option<JobResult> {
    let status = worker.status();
    let found = status.into_iter().find(|status| status.job == Job::Mail);
    found.and_then(|status| status.last_result)
}

#[tokio::test]
async fn a_run_takes_mail_in_for_the_budget_it_goes_to() {
    let (home, s3) = (Home::new().await, FakeS3::start().await);
    s3.put("mail/m1", receipt_mail(SENDER, "m1", RECEIPT));
    let worker = assemble(&home, mail(&home, &s3, Some(FILE)));
    assert!(worker.features().mail);
    assert!(worker.run_now(FILE).await.unwrap());
    for _ in 0..200 {
        if mail_result(&worker).is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(mail_result(&worker), Some(JobResult::Ok));
    assert!(s3.keys().is_empty(), "the message was taken");
}

#[tokio::test]
async fn a_run_of_another_budget_leaves_the_mail_where_it_is() {
    let (home, s3) = (Home::new().await, FakeS3::start().await);
    s3.put("mail/m1", receipt_mail(SENDER, "m1", RECEIPT));
    let worker = assemble(&home, mail(&home, &s3, Some("another-file")));
    assert!(worker.run_now(FILE).await.unwrap());
    for _ in 0..40 {
        if !worker.file_status(FILE).running {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(mail_result(&worker), None, "no mail step ran");
    assert_eq!(s3.keys().len(), 1);
}

#[tokio::test]
async fn mail_with_no_budget_named_among_several_waits_and_tells_the_admins() {
    let (home, s3) = (Home::new().await, FakeS3::start().await);
    s3.put("mail/m1", receipt_mail(SENDER, "m1", RECEIPT));
    let second = NewFile {
        id: "budget-second".to_owned(),
        group_id: "group-budget-second".to_owned(),
        sync_version: Some(2),
        name: "Second".to_owned(),
        owner_id: home.file.owner_id.clone(),
    };
    insert_file(&home.db, second).await.unwrap();
    // Two budgets and no `budget_file`: nothing says which one mail goes to.
    let worker = assemble(&home, mail(&home, &s3, None));
    assert!(worker.run_now(FILE).await.unwrap());
    let code = codes::MAIL_NO_BUDGET;
    for _ in 0..200 {
        if is_standing(&home.db, Source::Worker, code, None).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(is_standing(&home.db, Source::Worker, code, None).await);
    assert_eq!(mail_result(&worker), None, "no mail step ran");
    assert_eq!(s3.keys().len(), 1, "the mail waits");
}
