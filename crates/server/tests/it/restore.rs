//! A snapshot taken beside a serving server, restored into a fresh data directory, and a
//! second server started on it. Everyone and everything in it is invented.

use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;

use axum::Router;
use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Method, Request, StatusCode};
use chrono::Utc;
use fgbudget_actual_file::{DB_FILE, Limits, OpenMode, open, unpack};
use fgbudget_actual_queries::{Page, TransactionFilter, transactions};
use fgbudget_config::{Config, Overrides};
use fgbudget_server::{app, mint_dev_key, mint_dev_session, run_backup, served_state};
use fgbudget_sync_proto::{Message, MessageEnvelope, SyncRequest, SyncResponse, decode, encode};
use serde_json::{Value, json};
use tower::ServiceExt;

const SYNC_TYPE: &str = "application/actual-sync";
/// Earlier than anything these servers write: a client that has synced nothing.
const SINCE: &str = "2024-03-05T14:00:00.000Z-0000-0000000000000000";
const CLIENT_NODE: &str = "aaaa1111bbbb2222";

/// A development server's settings on `data`, so keys can be minted without a provider.
fn config(data: &Path) -> Config {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(b"dev_mode = true\n").unwrap();
    let args = Overrides {
        config: Some(file.path().to_owned()),
        data_dir: Some(data.to_owned()),
        ..Overrides::default()
    };
    fgbudget_config::load(args, |_| None).unwrap()
}

/// The server as `serve` builds it, without a socket.
async fn server(config: &Config) -> Router {
    let (state, _worker) = served_state(config).await.unwrap();
    let peer = SocketAddr::from(([127, 0, 0, 1], 40000));
    app(state, None).layer(MockConnectInfo(peer))
}

/// One request with a credential; `file_id` rides in the header Actual clients name it in.
async fn send(
    server: &Router,
    request: axum::http::request::Builder,
    credential: &str,
    body: Body,
) -> (StatusCode, Vec<u8>) {
    let request = request.header("x-actual-token", credential);
    let response = server.clone().oneshot(request.body(body).unwrap());
    let response = response.await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX).await;
    (status, bytes.unwrap().to_vec())
}

/// A request of fgbudget's own API; the `data` of its answer.
async fn api(
    server: &Router,
    method: Method,
    path: &str,
    credential: &str,
    data: Option<Value>,
) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(format!("/api/v1{path}"))
        .header("content-type", "application/json");
    let body = match data {
        Some(data) => Body::from(json!({ "data": data }).to_string()),
        None => Body::empty(),
    };
    let (status, bytes) = send(server, request, credential, body).await;
    let mut envelope: Value = serde_json::from_slice(&bytes).unwrap();
    (status, envelope["data"].take())
}

async fn api_ok(server: &Router, method: Method, path: &str, key: &str, data: Value) -> Value {
    let label = format!("{method} {path}");
    let (status, data) = api(server, method, path, key, Some(data)).await;
    assert!(status.is_success(), "{label}: {status} {data}");
    data
}

async fn api_get(server: &Router, path: &str, key: &str) -> Value {
    let (status, data) = api(server, Method::GET, path, key, None).await;
    assert_eq!(status, StatusCode::OK, "GET {path}: {data}");
    data
}

/// An Actual client's JSON request; the whole answer.
async fn actual(server: &Router, method: Method, path: &str, key: &str, body: Value) -> Value {
    let request = Request::builder()
        .method(method.clone())
        .uri(path)
        .header("content-type", "application/json");
    let body = if body.is_null() {
        Body::empty()
    } else {
        Body::from(body.to_string())
    };
    let (status, bytes) = send(server, request, key, body).await;
    assert_eq!(status, StatusCode::OK, "{method} {path}");
    serde_json::from_slice(&bytes).unwrap()
}

/// The amounts of the transactions in a downloaded budget file.
async fn downloaded_amounts(zip: &[u8]) -> Vec<i64> {
    let dir = tempfile::tempdir().unwrap();
    unpack(zip, &Limits::default(), dir.path()).await.unwrap();
    let db = open(&dir.path().join(DB_FILE), OpenMode::ReadOnly).await;
    let db = db.unwrap();
    let page = Page {
        limit: 500,
        after: None,
    };
    let found = transactions(&db, &TransactionFilter::default(), &page).await;
    let found = found.unwrap().transactions;
    db.close().await.unwrap();
    found.iter().map(|row| row.amount).collect()
}

/// The restore of `DEPLOYMENT.md`: `server.db` and each budget's blob, nothing else.
fn restore(snapshot: &Path, data: &Path) {
    std::fs::copy(snapshot.join("server.db"), data.join("server.db")).unwrap();
    for budget in std::fs::read_dir(snapshot.join("budgets")).unwrap() {
        let budget = budget.unwrap();
        let to = data.join("budgets").join(budget.file_name());
        std::fs::create_dir_all(&to).unwrap();
        std::fs::copy(budget.path().join("blob.zip"), to.join("blob.zip")).unwrap();
    }
}

#[tokio::test]
async fn restore_a_snapshot_into_a_fresh_directory_serves_the_budget_its_people_and_its_log() {
    // The first server: ada owns a budget she shares with bo, and enters a transaction.
    let first_data = tempfile::tempdir().unwrap();
    let first_config = config(first_data.path());
    let ada = mint_dev_key(&first_config, "ada", false).await.unwrap();
    let ada_session = mint_dev_session(&first_config, "ada").await.unwrap();
    let bo = mint_dev_key(&first_config, "bo", true).await.unwrap();
    let first = server(&first_config).await;

    let made = json!({"name": "Household"});
    let budget = api_ok(&first, Method::POST, "/budgets", &ada, made).await;
    let budget = budget["id"].as_str().unwrap().to_owned();
    let users = actual(&first, Method::GET, "/admin/users", &ada, Value::Null).await;
    let users = users.as_array().unwrap().clone();
    let bo_user = users.iter().find(|user| user["userName"] == "bo").unwrap();
    let share = json!({"fileId": budget, "userId": bo_user["id"]});
    actual(&first, Method::POST, "/admin/access", &ada, share).await;

    // Made after the budget's blob was stored: these live in the log and the live copy only.
    let scoped = |path: &str| format!("{path}?budget={budget}");
    let account = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let account = api_ok(&first, Method::POST, &scoped("/accounts"), &ada, account).await;
    let account = account["id"].as_str().unwrap().to_owned();
    let entered = json!({
        "date": "2026-03-05", "account_id": account, "payee_name": "Pelican Grocery",
        "category_id": null, "amount": -1234, "notes": "", "cleared": false,
        "transfer_account_id": null, "splits": [],
    });
    api_ok(
        &first,
        Method::POST,
        &scoped("/transactions"),
        &ada,
        entered,
    )
    .await;

    // The snapshot, while the first server still holds its database and its open budget.
    let backups = tempfile::tempdir().unwrap();
    let snapshot = run_backup(&first_config, backups.path()).await.unwrap();

    // A new server on a directory that holds nothing but what was restored.
    let second_data = tempfile::tempdir().unwrap();
    restore(&snapshot, second_data.path());
    let second = server(&config(second_data.path())).await;

    // The budget and its people: ada's key and session, bo's read-only key and his share.
    let budgets = api_get(&second, "/budgets", &ada).await;
    assert_eq!(budgets[0]["id"], budget.as_str(), "{budgets}");
    assert_eq!(budgets[0]["name"], "Household");
    let session = api_get(&second, "/session", &ada_session).await;
    assert_eq!(session["role"], "admin", "{session}");
    let shared = api_get(&second, "/budgets", &bo).await;
    assert_eq!(
        shared[0]["id"],
        budget.as_str(),
        "bo lost his share: {shared}"
    );
    let payee = Some(json!({"name": "Lantern Cafe"}));
    let (refused, _) = api(&second, Method::POST, &scoped("/payees"), &bo, payee).await;
    assert_eq!(refused, StatusCode::FORBIDDEN, "bo's key was read-only");

    // The latest changes, which the blob never held, through fgbudget's own API.
    let listed = api_get(&second, &scoped("/transactions"), &bo).await;
    let items = listed["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{listed}");
    assert_eq!(items[0]["amount"], -1234);
    assert_eq!(items[0]["payee_name"], "Pelican Grocery");

    // An Actual client's download holds them too.
    let download = Request::get("/sync/download-user-file").header("x-actual-file-id", &budget);
    let (status, zip) = send(&second, download, &ada, Body::empty()).await;
    assert_eq!(status, StatusCode::OK, "the download was refused");
    assert_eq!(downloaded_amounts(&zip).await, [-1234]);

    // And it syncs: the log comes back, and a client's message reaches the live copy.
    let info = Request::get("/sync/get-user-file-info").header("x-actual-file-id", &budget);
    let (status, info) = send(&second, info, &ada, Body::empty()).await;
    assert_eq!(status, StatusCode::OK, "the file's info was refused");
    let info: Value = serde_json::from_slice(&info).unwrap();
    let group = info["data"]["groupId"].as_str().unwrap().to_owned();
    let renamed = Message {
        dataset: "accounts".to_owned(),
        row: account.clone(),
        column: "name".to_owned(),
        value: "S:Rainy Day".to_owned(),
    };
    let now = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ");
    let request = SyncRequest {
        messages: vec![MessageEnvelope {
            timestamp: format!("{now}-0000-{CLIENT_NODE}"),
            is_encrypted: false,
            content: encode(&renamed),
        }],
        file_id: budget.clone(),
        group_id: group,
        key_id: String::new(),
        since: SINCE.to_owned(),
    };
    let sync = Request::post("/sync/sync").header("content-type", SYNC_TYPE);
    let (status, answer) = send(&second, sync, &ada, Body::from(encode(&request))).await;
    assert_eq!(status, StatusCode::OK, "the sync was refused");
    let answer: SyncResponse = decode(&answer).unwrap();
    assert!(!answer.messages.is_empty(), "the restored log was empty");
    assert!(!answer.merkle.is_empty());
    let accounts = api_get(&second, &scoped("/accounts"), &ada).await;
    assert_eq!(accounts[0]["name"], "Rainy Day", "{accounts}");
}
