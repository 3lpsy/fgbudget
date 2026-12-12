//! Reference data behind the real router: a worker whose reference service and inbox share
//! the test server's database and budgets, with or without a fake model. All text is invented.

use std::sync::Arc;
use std::time::Duration;

use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_categorizer::{Categorizer, Endpoint, Settings as ModelSettings};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_reference::{ContextSettings, ContextSource};
use fgbudget_reference_jobs::{ReferenceJobs, ReferenceSettings};
use fgbudget_worker::{Services, Worker, WorkerSettings};
use serde_json::{Value, json};

use super::TestApp;
use super::bridge::until;

pub const SUMMARY: &str = "/reference/summary";
pub const PAGE: &str = "/reference/page";
pub const CONTEXT: &str = "/reference/context";
/// Shaped like a document's id and nobody's.
pub const NO_DOCUMENT: &str = "5d7f9b1c-3e5a-4c7e-9a1b-3c5e7a9b1d24";

/// Turns reference data on for this server with these settings, and a model when given one.
/// The inbox carries reference context as the server's would.
pub fn reference_on(
    app: &mut TestApp,
    model: Option<&FakeModel>,
    settings: ReferenceSettings,
) -> Arc<Worker> {
    let categorizer = model.map(|model| {
        let endpoint = Endpoint::parse(&model.url()).unwrap();
        let mut settings = ModelSettings::new(endpoint, "invented-model");
        settings.request_timeout = Duration::from_secs(120);
        Categorizer::new(reqwest::Client::new(), settings).unwrap()
    });
    let context = ContextSettings {
        context_chars: settings.context_chars,
        expiring_days: settings.expiring_days,
        dates: settings.dates,
    };
    let budgets = Arc::clone(&app.state.budgets);
    let inbox = Inbox::new(
        app.db.clone(),
        Arc::clone(&budgets),
        categorizer,
        InboxSettings::default(),
    );
    let inbox = Arc::new(
        inbox
            .unwrap()
            .with_reference(ContextSource::new(app.db.clone(), context)),
    );
    let jobs = ReferenceJobs::new(app.db.clone(), budgets, Arc::clone(&inbox), settings);
    let services = Services {
        bank: None,
        inbox,
        mail: None,
        reference: Some(Arc::new(jobs)),
        declared: None,
        recurring: None,
    };
    let worker = Worker::new(app.db.clone(), services, WorkerSettings::default());
    app.set_bridge(Arc::clone(&worker));
    worker
}

pub fn document(id: &str) -> String {
    format!("/reference/documents/{id}")
}

pub fn jobs_of(id: &str) -> String {
    format!("/reference/documents/{id}/jobs")
}

/// A pasted document kept for one job: its detail.
pub async fn pasted(app: &TestApp, token: &str, title: &str, text: &str) -> Value {
    let data = json!({"title": title, "source": "paste", "text": text, "lifespan": "job"});
    app.api_made("/reference", token, data).await
}

/// Starts a job and waits for it to end: the job as it ended.
pub async fn ran(app: &TestApp, token: &str, document: &str, job: Value) -> Value {
    let started = app.api_made(&jobs_of(document), token, job).await;
    assert_eq!(started["state"], "running", "{started}");
    let path = format!("/reference/jobs/{}", started["id"].as_str().unwrap());
    until(app, &path, token, |job| job["state"] != "running").await
}

/// A job's body over one day.
pub fn job(today: &str, use_model: bool, rules: Value) -> Value {
    json!({"from": today, "to": today, "use_model": use_model, "rules": rules})
}
