//! The bridge services behind the real router: a worker over the test server's own database
//! and budgets, talking to the loopback fakes. Every bank, payee and amount is invented.

use std::fmt::{Debug, Write};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use fgbudget_bank_sync::{BankSync, SealKey, Settings};
use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_categorizer::{Categorizer, Endpoint, Settings as ModelSettings};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_simplefin::Limits;
use fgbudget_worker::{RecurringStep, Services, Worker, WorkerSettings};
use serde_json::Value;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt};

use super::TestApp;

fn bank_sync(app: &TestApp) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    BankSync::new(
        app.db.clone(),
        Arc::clone(&app.state.budgets),
        reqwest::Client::new(),
        Limits::default(),
        key,
        Settings::default(),
    )
    .unwrap()
}

/// A worker for this server: with or without bank sync, with or without a model. Its
/// schedule is not started, as on a server with `[worker] enabled` off.
pub fn worker(app: &TestApp, with_bank: bool, model: Option<&FakeModel>) -> Arc<Worker> {
    let timeout = Duration::from_secs(120);
    built(app, with_bank, model, timeout, InboxSettings::default())
}

/// A worker with a model whose requests time out after `timeout`, and these inbox settings.
pub fn worker_set(
    app: &TestApp,
    model: &FakeModel,
    timeout: Duration,
    inbox: InboxSettings,
) -> Arc<Worker> {
    built(app, false, Some(model), timeout, inbox)
}

fn built(
    app: &TestApp,
    with_bank: bool,
    model: Option<&FakeModel>,
    timeout: Duration,
    inbox: InboxSettings,
) -> Arc<Worker> {
    let categorizer = model.map(|model| {
        let endpoint = Endpoint::parse(&model.url()).unwrap();
        let mut settings = ModelSettings::new(endpoint, "invented-model");
        settings.request_timeout = timeout;
        Categorizer::new(reqwest::Client::new(), settings).unwrap()
    });
    let inbox = Inbox::new(
        app.db.clone(),
        Arc::clone(&app.state.budgets),
        categorizer,
        inbox,
    )
    .unwrap();
    let services = Services {
        bank: with_bank.then(|| bank_sync(app)),
        inbox: Arc::new(inbox),
        mail: None,
        reference: None,
        declared: None,
        // The server's own upkeep, so a pass here and a scan through the router share what they saw.
        recurring: app.state.recurring.settings.enabled.then(|| RecurringStep {
            upkeep: Arc::clone(&app.state.recurring),
            budgets: Arc::clone(&app.state.budgets),
        }),
    };
    let settings = WorkerSettings {
        model: model.map(|_| "invented-model".to_owned()),
        ..WorkerSettings::default()
    };
    Worker::new(app.db.clone(), services, settings)
}

/// Asks `path` until `is_done` likes the answer: a requested sync runs in the background.
pub async fn until(
    app: &TestApp,
    path: &str,
    token: &str,
    is_done: impl Fn(&Value) -> bool,
) -> Value {
    for _ in 0..200 {
        let answer = app.api_get(path, token).await;
        if is_done(&answer) {
            return answer;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{path} never answered what the test waits for");
}

/// Every event and span field logged while its guard lives, as text.
#[derive(Clone, Default)]
pub struct Captured(Arc<Mutex<Vec<String>>>);

struct Text(String);

impl Visit for Text {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let _ = write!(self.0, " {}={value:?}", field.name());
    }
}

impl Captured {
    fn push(&self, text: Text) {
        self.0.lock().unwrap().push(text.0);
    }

    pub fn lines(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl<S: Subscriber> Layer<S> for Captured {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let mut text = Text(String::new());
        event.record(&mut text);
        self.push(text);
    }

    fn on_new_span(&self, attributes: &Attributes<'_>, _: &Id, _: Context<'_, S>) {
        let mut text = Text(String::new());
        attributes.record(&mut text);
        self.push(text);
    }

    fn on_record(&self, _: &Id, values: &Record<'_>, _: Context<'_, S>) {
        let mut text = Text(String::new());
        values.record(&mut text);
        self.push(text);
    }
}

// With one subscriber alive, tracing settles a callsite from the first thread to reach it,
// so a test beside this one could switch a callsite off. A second, idle one prevents that.
static WITNESS: OnceLock<tracing::Dispatch> = OnceLock::new();

/// Captures this thread's log until the guard drops. A `#[tokio::test]` runs on one thread,
/// so that is everything the request and the services log.
pub fn capture() -> (Captured, tracing::subscriber::DefaultGuard) {
    WITNESS.get_or_init(|| tracing::Dispatch::new(tracing_subscriber::registry()));
    let captured = Captured::default();
    let subscriber = tracing_subscriber::registry().with(captured.clone());
    (
        captured.clone(),
        tracing::subscriber::set_default(subscriber),
    )
}
