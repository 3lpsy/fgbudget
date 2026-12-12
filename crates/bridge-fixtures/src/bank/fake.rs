use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::{Path, RawQuery, State};
use axum::http::header::{HeaderName, LOCATION};
use axum::http::{StatusCode, Uri};
use axum::routing::{get, post};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::home::at;

#[derive(Default)]
struct Bank {
    accounts: Vec<Value>,
    errors: Vec<Value>,
    /// Version 2's `connections`, for accounts that carry a `conn_id`.
    connections: Vec<Value>,
    /// The status `/accounts` answers with instead of its data.
    failure: Option<u16>,
    /// How long `/accounts` waits before it answers.
    stall: Option<Duration>,
    claims: u32,
    /// Whether `/accounts` first sends its caller to another path of this bridge.
    is_moved: bool,
    /// Whether `/accounts` sends its caller to another host, which the client refuses.
    is_elsewhere: bool,
    /// How many tokens a person made after the first; the newest is the only one accepted.
    renewals: u32,
    /// How long `/claim` waits before it answers.
    claim_stall: Option<Duration>,
    queries: Vec<String>,
}

type Shared = Arc<Mutex<Bank>>;

/// A SimpleFIN bridge on loopback: one claim per token, then `/accounts` with whatever the
/// test set.
pub struct FakeBank {
    address: SocketAddr,
    shared: Shared,
}

/// The path segment of the token a person made after `renewals` others.
fn token_name(renewals: u32) -> String {
    match renewals {
        0 => "demo".to_owned(),
        made => format!("demo-{made}"),
    }
}

async fn claim(
    State(shared): State<Shared>,
    State(address): State<SocketAddr>,
    Path(token): Path<String>,
) -> (StatusCode, String) {
    let stall = shared.lock().unwrap().claim_stall;
    if let Some(stall) = stall {
        tokio::time::sleep(stall).await;
    }
    let mut bank = shared.lock().unwrap();
    // An older token is dead, as one a person replaced is.
    if token != token_name(bank.renewals) {
        return (StatusCode::FORBIDDEN, String::new());
    }
    bank.claims += 1;
    if bank.claims > 1 {
        return (StatusCode::FORBIDDEN, String::new());
    }
    (
        StatusCode::OK,
        format!("http://demo:invented-pass@{address}/simplefin"),
    )
}

/// The accounts with a `balance-date` on each that names none: noon of the day the read was
/// made on, which a sync's `end-date` is two midnights after.
fn dated(accounts: &[Value], query: &str) -> Vec<Value> {
    let end = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("end-date="))
        .and_then(|seconds| seconds.parse::<i64>().ok());
    let fresh = end.map_or_else(|| at("2026-03-10").timestamp(), |end| end - 36 * 3600);
    let mut accounts = accounts.to_vec();
    for account in &mut accounts {
        if account.get("balance-date").is_none() {
            account["balance-date"] = json!(fresh);
        }
    }
    accounts
}

type Answer = (StatusCode, [(HeaderName, String); 1], String);

fn answer(status: StatusCode, location: String, body: String) -> Answer {
    (status, [(LOCATION, location)], body)
}

async fn accounts(State(shared): State<Shared>, uri: Uri, RawQuery(query): RawQuery) -> Answer {
    if shared.lock().unwrap().is_elsewhere {
        let to = "https://elsewhere.example.test/simplefin/accounts".to_owned();
        return answer(StatusCode::TEMPORARY_REDIRECT, to, String::new());
    }
    if shared.lock().unwrap().is_moved && uri.path() == "/simplefin/accounts" {
        let to = format!("/simplefin/moved/accounts?{}", query.unwrap_or_default());
        return answer(StatusCode::TEMPORARY_REDIRECT, to, String::new());
    }
    let stall = shared.lock().unwrap().stall;
    if let Some(stall) = stall {
        tokio::time::sleep(stall).await;
    }
    let mut bank = shared.lock().unwrap();
    bank.queries.push(query.unwrap_or_default());
    if let Some(status) = bank.failure {
        return answer(
            StatusCode::from_u16(status).unwrap(),
            String::new(),
            String::new(),
        );
    }
    let asked = bank.queries.last().map(String::as_str).unwrap_or_default();
    let body = json!({
        "errors": [],
        "errlist": bank.errors,
        "connections": bank.connections,
        "accounts": dated(&bank.accounts, asked),
    });
    answer(StatusCode::OK, String::new(), body.to_string())
}

#[derive(Clone)]
struct BankState(Shared, SocketAddr);

impl axum::extract::FromRef<BankState> for Shared {
    fn from_ref(state: &BankState) -> Self {
        state.0.clone()
    }
}

impl axum::extract::FromRef<BankState> for SocketAddr {
    fn from_ref(state: &BankState) -> Self {
        state.1
    }
}

impl FakeBank {
    pub async fn start() -> Self {
        let shared = Shared::default();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = Router::new()
            .route("/claim/{token}", post(claim))
            .route("/simplefin/accounts", get(accounts))
            .route("/simplefin/moved/accounts", get(accounts))
            .with_state(BankState(shared.clone(), address));
        tokio::spawn(async move { axum::serve(listener, app).await });
        Self { address, shared }
    }

    /// A setup token for this bridge. It can be claimed once.
    pub fn token(&self) -> String {
        let name = token_name(self.shared.lock().unwrap().renewals);
        STANDARD.encode(format!("http://{}/claim/{name}", self.address))
    }

    /// Makes a new token, as a person would: another text, claimable once, the old one dead.
    pub fn renew_token(&self) {
        let mut bank = self.shared.lock().unwrap();
        bank.renewals += 1;
        bank.claims = 0;
    }

    /// How many claims the bridge accepted or refused of the current token.
    pub fn claims(&self) -> u32 {
        self.shared.lock().unwrap().claims
    }

    /// Makes `/claim` wait this long before its answer; `None` answers at once again.
    pub fn stall_claims(&self, wait: Option<Duration>) {
        self.shared.lock().unwrap().claim_stall = wait;
    }

    pub fn set_accounts(&self, accounts: Vec<Value>) {
        self.shared.lock().unwrap().accounts = accounts;
    }

    /// The answer's `connections`, as protocol version 2 lists the logins behind the accounts.
    pub fn set_connections(&self, connections: Vec<Value>) {
        self.shared.lock().unwrap().connections = connections;
    }

    /// Makes `/accounts` answer with a redirect to another path here, which then answers.
    pub fn move_accounts(&self, is_moved: bool) {
        self.shared.lock().unwrap().is_moved = is_moved;
    }

    /// Makes `/accounts` answer with a redirect to another host, or as before for `false`.
    pub fn send_elsewhere(&self, is_elsewhere: bool) {
        self.shared.lock().unwrap().is_elsewhere = is_elsewhere;
    }

    /// Structured errors of the answer, such as `con.auth`.
    pub fn set_errors(&self, errors: Vec<Value>) {
        self.shared.lock().unwrap().errors = errors;
    }

    /// Makes `/accounts` answer with a status, or with its data again for `None`.
    pub fn fail(&self, status: Option<u16>) {
        self.shared.lock().unwrap().failure = status;
    }

    /// Makes `/accounts` wait this long before its answer, so a caller with a shorter timeout
    /// gives up on it; `None` answers at once again.
    pub fn stall(&self, wait: Option<Duration>) {
        self.shared.lock().unwrap().stall = wait;
    }

    /// The query string of every `/accounts` request so far.
    pub fn queries(&self) -> Vec<String> {
        self.shared.lock().unwrap().queries.clone()
    }
}
