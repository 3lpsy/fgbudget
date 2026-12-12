//! A journey on the real backend: the candidate as a development server with the web UI it
//! embeds, someone signed in through `dev-key`, and a reader of the API beside the browser.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::Value;

use crate::{App, Browser, Outcome, Server, Viewport, server_binary, skip};

/// The owner every live journey signs in as.
const OWNER: &str = "ada";

/// FGBUDGET_E2E_LIVE_UI_DIR serves a local `dist/` without rebuilding the server around it.
fn live_ui_dir() -> Option<PathBuf> {
    std::env::var_os("FGBUDGET_E2E_LIVE_UI_DIR").map(PathBuf::from)
}

/// The real web UI as files, for a journey that serves it from its own process: the override
/// above, else the browser gate's `dist/app/`, else a local `dist/`.
pub fn real_ui_dir() -> Option<PathBuf> {
    let root = crate::inputs::workspace();
    let built = ["dist/app", "dist"].map(|dir| root.join(dir));
    let mut found = live_ui_dir().into_iter().chain(built);
    found.find(|dir| dir.join("index.html").is_file())
}

/// The API as a second client reads it, with the owner's own credential.
pub struct Reader {
    base: String,
    token: String,
    budget: OnceLock<String>,
    client: reqwest::Client,
}

impl Reader {
    /// Reads the server at `base` with a credential of its own.
    pub fn new(base: &str, token: String) -> Self {
        let client = reqwest::Client::builder().no_proxy().build();
        Self {
            base: base.to_owned(),
            token,
            budget: OnceLock::new(),
            client: client.unwrap_or_else(|error| panic!("{error}")),
        }
    }

    /// Names the budget every later request is about: needed once the person has two.
    pub fn name_budget(&self, id: &str) {
        let _ = self.budget.set(id.to_owned());
    }

    fn url(&self, path: &str) -> String {
        let url = format!("{}/api/v1{path}", self.base);
        match self.budget.get() {
            Some(id) if path.contains('?') => format!("{url}&budget={id}"),
            Some(id) => format!("{url}?budget={id}"),
            None => url,
        }
    }

    /// A fresh `GET /api/v1<path>`: the `data` of its answer.
    pub async fn get(&self, path: &str) -> Outcome<Value> {
        let url = self.url(path);
        self.answer(path, self.client.get(&url)).await
    }

    /// A write another client makes while the page is open: `POST /api/v1<path>`.
    pub async fn post(&self, path: &str, data: Value) -> Outcome<Value> {
        let url = self.url(path);
        let body = serde_json::json!({ "data": data }).to_string();
        let request = self.client.post(&url).body(body);
        self.answer(path, request.header("content-type", "application/json"))
            .await
    }

    /// Runs upstream's own client against this server and one of its budgets, with Node and
    /// the client's npm install in `work`. Every line the check reports is the error.
    pub fn upstream_check(&self, work: &Path, budget: &str) -> Outcome {
        crate::upstream_check(&self.base, &self.token, work, Some(budget)).map(drop)
    }

    async fn answer(&self, path: &str, request: reqwest::RequestBuilder) -> Outcome<Value> {
        let reply = request.bearer_auth(&self.token).send().await;
        let reply = reply.map_err(|e| format!("{path}: {e}"))?;
        let status = reply.status();
        let text = reply.text().await.map_err(|e| format!("{path}: {e}"))?;
        let mut body: Value =
            serde_json::from_str(&text).map_err(|e| format!("{path}: {e}: {text}"))?;
        if !status.is_success() {
            return Err(format!("{path}: {status} {body}"));
        }
        Ok(body["data"].take())
    }
}

impl App {
    /// The development server and a browser at `viewport`, nobody signed in yet. The session
    /// token signs the owner in when a page is loaded with `#token=<it>`.
    pub async fn start_live(viewport: Viewport) -> Option<(Self, Reader, String)> {
        let Some(binary) = server_binary() else {
            skip("no candidate server (FORGE_CI_INPUT_SERVER_PATH or FGBUDGET_E2E_BINARY)");
            return None;
        };
        let started = Server::start_dev(&binary, live_ui_dir().as_deref()).await;
        let server = started.unwrap_or_else(|error| panic!("{error}"));
        let minted = server.dev_token(OWNER, true).and_then(|session| {
            let key = server.dev_token(OWNER, false)?;
            Ok((session, key))
        });
        let (session, key) = minted.unwrap_or_else(|error| panic!("{error}"));
        let reader = Reader::new(&server.base, key);
        let browser = Browser::open(&server.base).await?;
        let app = Self::assemble(Some(server), browser, viewport).await;
        Some((app, reader, session))
    }
}
