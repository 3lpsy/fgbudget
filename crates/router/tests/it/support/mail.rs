//! Received mail behind the real router: a worker whose mail service reads a fake bucket over
//! the test server's own database and budgets. Every sender, merchant and amount is invented.

use std::sync::Arc;
use std::time::Duration;

use axum::http::Method;
use chrono::Utc;
use fgbudget_bridge_fixtures::{BUCKET, FakeModel, FakeS3, KEY_ID, REGION, SECRET, SENDER};
use fgbudget_categorizer::{Endpoint, Settings};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_mail_intake::{Inbound, Mail, MailSettings, Wish};
use fgbudget_mail_read::{ModelReader, ModelSettings};
use fgbudget_receipts::message::{Allowlist, SenderPolicy};
use fgbudget_receipts::store::{Credentials, Store, StoreConfig, StoreLimits};
use fgbudget_worker::{Services, Worker, WorkerSettings};
use serde_json::{Value, json};
use tokio::sync::mpsc::Receiver;

use super::TestApp;
use super::api::HOME;

pub const SUMMARY: &str = "/mail/summary";
pub const PAGE: &str = "/mail/page";
pub const RULES: &str = "/mail/rules";
pub const RULES_PAGE: &str = "/mail/rules/page";
/// Shaped like a message's id and nobody's.
pub const NO_MAIL: &str = "3e5a7c9d-1b2f-4a6c-8d0e-2f4a6c8e0b13";

pub const RECEIPT: &str = "Thanks for your order.\nOrder #PG-10442\nOat milk 6.98\n\
                           Sourdough loaf 4.50\nTotal $12.40\n";

/// What a test holds of the mail service: its bucket and what it asks the server for.
pub struct MailDesk {
    pub s3: FakeS3,
    pub mail: Arc<Mail>,
    pub wishes: Receiver<Wish>,
}

impl MailDesk {
    /// The mail step of a run, as the worker takes it.
    pub async fn run(&self) {
        self.mail.run(HOME, Utc::now()).await.unwrap();
    }

    pub fn deliver(&self, key: &str, bytes: Vec<u8>) {
        self.s3.put(&format!("mail/{key}"), bytes);
    }
}

/// Turns received mail on for this server, for the HOME budget, with no model.
pub async fn mail_on(app: &mut TestApp) -> MailDesk {
    mail_reading(app, None).await
}

/// A reader that asks this fake model.
pub fn reader(model: &FakeModel) -> ModelReader {
    let endpoint = Endpoint::parse(&model.url()).unwrap();
    let mut settings = Settings::new(endpoint, "gemma-4-12b");
    settings.request_timeout = Duration::from_millis(500);
    ModelReader::new(reqwest::Client::new(), ModelSettings::new(settings)).unwrap()
}

/// Turns received mail on for the HOME budget, reading with the model when one is given.
pub async fn mail_reading(app: &mut TestApp, model: Option<ModelReader>) -> MailDesk {
    let s3 = FakeS3::start().await;
    let target = StoreConfig {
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
        target,
        credentials,
        StoreLimits::default(),
    );
    let policy = SenderPolicy::new(Allowlist::new(&[SENDER]).unwrap());
    let inbound = Inbound {
        store: store.unwrap(),
        policy,
    };
    let settings = MailSettings::new(7, 0).unwrap();
    let budgets = Arc::clone(&app.state.budgets);
    let (mail, wishes) = Mail::new(app.db.clone(), budgets, settings, Some(inbound), model);
    let address = Some("mail@in.example.test".to_owned());
    let mail = Arc::new(mail.with_target(Some(HOME.to_owned()), address));
    let inbox = Inbox::new(
        app.db.clone(),
        Arc::clone(&app.state.budgets),
        None,
        InboxSettings::default(),
    );
    let services = Services {
        bank: None,
        inbox: Arc::new(inbox.unwrap()),
        mail: Some(Arc::clone(&mail)),
        reference: None,
        declared: None,
        recurring: None,
    };
    let worker: Arc<Worker> = Worker::new(app.db.clone(), services, WorkerSettings::default());
    app.set_bridge(worker);
    MailDesk { s3, mail, wishes }
}

pub fn message(id: &str) -> String {
    format!("/mail/messages/{id}")
}

pub fn rule(id: &str) -> String {
    format!("/mail/rules/{id}")
}

pub fn details(transaction: &str) -> String {
    format!("/transactions/{transaction}/details")
}

/// A message pasted by a person: its detail.
pub async fn pasted(app: &TestApp, token: &str, sender: &str, text: &str) -> Value {
    let data = json!({"subject": "Your receipt", "sender": sender, "text": text});
    app.api_made("/mail", token, data).await
}

pub async fn set_account(app: &TestApp, token: &str, account: &str) {
    let data = Some(json!({ "account_id": account }));
    app.api_ok(Method::PUT, "/mail/settings", token, data).await;
}

/// A rule of one condition, as `POST /mail/rules` takes it.
pub fn rule_of(kind: &str, value: &str, actions: Value) -> Value {
    json!({
        "name": "Invented rule",
        "conditions": [{"kind": kind, "value": value}],
        "actions": actions,
    })
}
