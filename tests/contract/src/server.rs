use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;

use chrono::Utc;
use fgbudget_bridge_fixtures::{FakeBank, FakeModel};
use fgbudget_config::{Config, Overrides, SavedConfig};
use fgbudget_log_store::LogStore;
use fgbudget_logging::{Level, LogEntry};
use fgbudget_notices::{Notice, Source, codes, messages, report};
use fgbudget_orm::DbConnection;
use fgbudget_queries::reserve_bank_requests;
use fgbudget_server::{app, mint_dev_key, mint_dev_session, served_state};
use fgbudget_webui_apiclient::HttpBackend;
use fgbudget_webui_model::{BudgetApi, BudgetInput, BudgetRef};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::HttpTransport;

/// The web UI's client, on real HTTP.
pub type Client = HttpBackend<HttpTransport>;

/// A development server with an empty data directory, as `serve` wires it, on a loopback
/// port. It stops when dropped.
pub struct Household {
    origin: String,
    config: Config,
    db: DbConnection,
    log_store: Option<Arc<LogStore>>,
    serving: JoinHandle<()>,
    _data: tempfile::TempDir,
}

/// The settings `serve` would load from a config file that turns `dev_mode` on and holds
/// `extra`, the tables a test switches on.
fn config(data: &std::path::Path, extra: &str) -> (Config, SavedConfig) {
    let file = data.join("config.toml");
    std::fs::write(&file, format!("dev_mode = true\n{extra}")).unwrap();
    let args = Overrides {
        config: Some(file),
        data_dir: Some(data.to_owned()),
        ..Overrides::default()
    };
    SavedConfig::open(args, |_| None).unwrap()
}

impl Household {
    pub async fn start() -> Self {
        Self::start_with(|_| String::new()).await
    }

    /// The same server with the config tables `extra` writes; it is handed the data directory
    /// for the files those tables name.
    pub async fn start_with(extra: impl FnOnce(&Path) -> String) -> Self {
        let data = tempfile::tempdir().unwrap();
        let (config, settings) = config(data.path(), &extra(data.path()));
        // The state and services exactly as `serve` wires them; the worker's schedule is not run.
        let (mut state, _worker) = served_state(&config).await.unwrap();
        state.config = Some(Arc::new(settings));
        let db = state.db.clone();
        let log_store = state.observe.log_store.clone();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let service = app(state, None).into_make_service_with_connect_info::<SocketAddr>();
        let serving = tokio::spawn(async move {
            axum::serve(listener, service).await.unwrap();
        });
        Self {
            origin,
            config,
            db,
            log_store,
            serving,
            _data: data,
        }
    }

    /// Writes one record into the kept log, as the server's writer would: a test process has
    /// no logging of its own to feed it. Only on a server started with `log.store_enabled`.
    pub async fn store_log(&self, at_ms: i64, is_warning: bool, message: &str) {
        let entry = LogEntry {
            seq: 0,
            at_ms,
            level: if is_warning { Level::Warn } else { Level::Info },
            target: "fgbudget_contract".to_owned(),
            message: message.to_owned(),
            fields: Default::default(),
        };
        let store = self
            .log_store
            .as_ref()
            .expect("the log store is not enabled");
        store.write(&[entry]).await.unwrap();
    }

    /// Files the notice a failed bank sync of `budget` leaves, as the worker would.
    pub async fn report_failed_sync(&self, budget: &str) {
        let notice = Notice::error(
            Source::BankSync,
            codes::BANK_SYNC_FAILED,
            messages::BANK_SYNC_FAILED,
        );
        report(&self.db, notice.for_budget(budget)).await;
    }

    /// Files the notice a bank that was not asked leaves: its connection used its day.
    pub async fn report_request_limit(&self, budget: &str) {
        let notice = Notice::error(
            Source::BankSync,
            codes::BANK_REQUEST_LIMIT,
            messages::BANK_REQUEST_LIMIT,
        );
        report(&self.db, notice.for_budget(budget)).await;
    }

    /// Spends the rest of the connection's day of requests to the bridge, as that many reads
    /// would. The claim that linked it was the first of them.
    pub async fn spend_bank_requests(&self, connection_id: &str) {
        let limit = self.config.bridge.simplefin.max_daily_requests;
        let rest = limit - 1;
        let spent = reserve_bank_requests(&self.db, connection_id, rest, limit, Utc::now()).await;
        assert_eq!(spent.unwrap(), None);
    }

    /// A client that has presented nothing.
    pub fn anonymous(&self) -> Client {
        HttpBackend::new(HttpTransport::new(&self.origin))
    }

    /// A client holding an API key of `user`, who is created if absent (the first is the owner).
    pub async fn key(&self, user: &str, read_only: bool) -> Client {
        let key = self.bearer(user, read_only).await;
        self.anonymous().with_token(key)
    }

    /// A new API key of `user` as its secret, for a client other than the web UI's.
    pub async fn bearer(&self, user: &str, read_only: bool) -> String {
        mint_dev_key(&self.config, user, read_only).await.unwrap()
    }

    /// Where the server listens, `http://127.0.0.1:<port>`.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// A client holding a session of `user`, as a sign-in leaves one.
    pub async fn session(&self, user: &str) -> Client {
        let token = mint_dev_session(&self.config, user).await.unwrap();
        self.anonymous().with_token(token)
    }

    /// The server, a first budget named Home and its owner's key: where most tests start.
    pub async fn with_budget() -> (Self, Client, BudgetRef) {
        Self::open(Self::start().await).await
    }

    /// A server with bank sync and a suggesting model on, its budget, and the loopback bank
    /// and model behind them.
    pub async fn with_bridge() -> (Self, Client, FakeBank, FakeModel) {
        let (bank, model) = (FakeBank::start().await, FakeModel::start().await);
        let model_url = model.url();
        let household = Self::start_with(|data| {
            let key = data.join("bank-sync-key");
            std::fs::write(&key, "5a".repeat(32)).unwrap();
            format!(
                "[bank_sync]\nenabled = true\nkey_file = {key:?}\n\
                 [categorizer]\nenabled = true\nbase_url = {model_url:?}\nmodel = \"invented-model\"\n"
            )
        });
        let (household, client, _) = Self::open(household.await).await;
        (household, client, bank, model)
    }

    async fn open(household: Self) -> (Self, Client, BudgetRef) {
        let client = household.key("ada", false).await;
        let input = BudgetInput {
            name: "Home".to_owned(),
        };
        let budget = client.create_budget(input).await.unwrap();
        client.open_budget(&budget.id);
        (household, client, budget)
    }
}

impl Drop for Household {
    fn drop(&mut self) {
        self.serving.abort();
    }
}
