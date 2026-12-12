//! The server as `serve` wires it, in this process, with bank sync and a suggesting model
//! switched on and pointed at loopback fakes. Every bank, payee and amount is invented.
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;

use fgbudget_bridge_fixtures::{FakeBank, FakeModel};
use fgbudget_config::{Config, Overrides};
use fgbudget_server::{app, mint_dev_key, mint_dev_session, served_state};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

pub struct Household {
    pub origin: String,
    pub bank: FakeBank,
    pub model: FakeModel,
    config: Config,
    serving: JoinHandle<()>,
    _data: tempfile::TempDir,
}

fn config(data: &Path, model_url: &str) -> Config {
    let key = data.join("bank-sync-key");
    std::fs::write(&key, "5a".repeat(32)).unwrap();
    let mut file = tempfile::NamedTempFile::new().unwrap();
    write!(
        file,
        "dev_mode = true\n[bank_sync]\nenabled = true\nkey_file = {key:?}\n\
         [categorizer]\nenabled = true\nbase_url = {model_url:?}\nmodel = \"invented-model\"\n"
    )
    .unwrap();
    let args = Overrides {
        config: Some(file.path().to_owned()),
        data_dir: Some(data.to_owned()),
        ..Overrides::default()
    };
    fgbudget_config::load(args, |_| None).unwrap()
}

impl Household {
    /// Serves the API and the web UI in `ui_dir` on a loopback port.
    pub async fn start(ui_dir: &Path) -> Self {
        let (bank, model) = (FakeBank::start().await, FakeModel::start().await);
        let data = tempfile::tempdir().unwrap();
        let config = config(data.path(), &model.url());
        let (state, _worker) = served_state(&config).await.unwrap();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let router = app(state, Some(ui_dir.to_owned()));
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        let serving = tokio::spawn(async move {
            axum::serve(listener, service).await.unwrap();
        });
        Self {
            origin,
            bank,
            model,
            config,
            serving,
            _data: data,
        }
    }

    /// A session of the owner, as a sign-in leaves one, and an API key the owner made.
    pub async fn tokens(&self) -> (String, String) {
        let session = mint_dev_session(&self.config, "ada").await.unwrap();
        let key = mint_dev_key(&self.config, "ada", false).await.unwrap();
        (session, key)
    }
}

impl Drop for Household {
    fn drop(&mut self) {
        self.serving.abort();
    }
}
