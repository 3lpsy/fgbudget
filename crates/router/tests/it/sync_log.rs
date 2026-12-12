//! `/sync/sync` and who may reach a file, through the real router: refusals as upstream words
//! them, authorization, ids that would leave the data directory, encryption, a live copy
//! left behind by a crash, and the server's own changes.

use crate::support::api::find;
use crate::support::budget::{
    Downloaded, NODE_A, NODE_B, account_named, budget_zip, envelope, root_hash, sync_request,
    timestamp, zip_with,
};
use crate::support::{RawReply, TestApp, three_users};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use fgbudget_actual_file::Metadata;
use fgbudget_file_store::FileId;
use fgbudget_queries::{LogEntry, append_sync_messages, find_file};
use fgbudget_sync_core::Change;
use fgbudget_sync_proto::{Message, MessageEnvelope, decode};
use fgbudget_sync_values::Value;
use serde_json::json;

const FILE: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e02";
const FIRST: &str = "7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c01";
const SECOND: &str = "7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c02";
const OK: &str = r#"{"status":"ok"}"#;
const INTERNAL: &str = r#"{"status":"error","reason":"internal-error"}"#;
const DENIED: &str = "file-access-not-allowed";
const NOW: u64 = 1_772_720_527_123;

fn assert_text(reply: &RawReply, status: StatusCode, text: &str, case: &str) {
    assert_eq!(reply.status, status, "{case}: {}", reply.text());
    assert_eq!(reply.text(), text, "{case}");
}

/// Stores a message in the group's log and nowhere else: a server that stopped between the
/// log's commit and the live copy's apply.
async fn log_only(app: &TestApp, group: &str, message: &MessageEnvelope) {
    let entry = LogEntry {
        timestamp: message.timestamp.clone(),
        content: message.content.clone(),
    };
    let appended = append_sync_messages(&app.db, group, &[entry]).await;
    assert_eq!(appended.unwrap().inserted, 1);
}

#[tokio::test]
async fn sync_refuses_as_upstream_words_it_and_stores_nothing_of_a_refused_batch() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (_zip, group) = app.uploaded(&bo, FILE).await;
    let bad = StatusCode::BAD_REQUEST;

    let unreadable = app.sync_bytes(&bo, vec![0xff, 0xff, 0xff, 0xff]).await;
    assert_text(
        &unreadable,
        StatusCode::INTERNAL_SERVER_ERROR,
        INTERNAL,
        "garbage",
    );
    let request = Request::post("/sync/sync")
        .header("x-actual-token", &bo)
        .header("content-type", "application/octet-stream");
    let body = Body::from(fgbudget_sync_proto::encode(&sync_request(
        FILE,
        &group,
        Vec::new(),
    )));
    let untyped = app.send_raw(request.body(body).unwrap()).await;
    assert_text(
        &untyped,
        StatusCode::INTERNAL_SERVER_ERROR,
        INTERNAL,
        "content type",
    );

    let mut request = sync_request(FILE, &group, Vec::new());
    request.since = String::new();
    let reply = app.sync(&bo, &request).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    let expected =
        json!({"details": "since-required", "reason": "unprocessable-entity", "status": "error"});
    assert_eq!(reply.json(), expected);

    let cases = [
        ("", group.as_str(), "", "invalid fileId"),
        ("budget@2026", group.as_str(), "", "invalid fileId"),
        ("non-existent-file-id", group.as_str(), "", "file-not-found"),
        (FILE, "another-group", "", "file-has-reset"),
        (FILE, "", "", "file-has-reset"),
        (FILE, group.as_str(), "key-1", "file-has-new-key"),
    ];
    for (file_id, group_id, key_id, expected) in cases {
        let mut request = sync_request(file_id, group_id, Vec::new());
        request.key_id = key_id.to_owned();
        let reply = app.sync(&bo, &request).await;
        assert_text(&reply, bad, expected, expected);
    }

    // One message the server cannot read refuses the whole batch.
    let sound = account_named(&timestamp(1, NODE_A), FIRST, "Savings");
    let mut sealed = account_named(&timestamp(2, NODE_A), SECOND, "Sealed");
    sealed.is_encrypted = true;
    let mut torn = account_named(&timestamp(2, NODE_A), SECOND, "Torn");
    torn.content = vec![0xff, 0xff, 0xff];
    let mut undated = account_named("not-a-timestamp", SECOND, "Undated");
    undated.content = sound.content.clone();
    let server_error = StatusCode::INTERNAL_SERVER_ERROR;
    let refused = [
        (sealed, bad, "encryption-not-supported"),
        (torn, bad, "invalid-message"),
        (undated, server_error, INTERNAL),
    ];
    for (message, status, expected) in refused {
        let request = sync_request(FILE, &group, vec![sound.clone(), message]);
        let reply = app.sync(&bo, &request).await;
        assert_text(&reply, status, expected, expected);
    }
    let after = app
        .synced(&bo, &sync_request(FILE, &group, Vec::new()))
        .await;
    assert!(after.messages.is_empty(), "a refused batch was stored");
    assert_eq!(after.merkle, "{}");

    // The route takes more than a JSON body may hold, and no more than upstream's limit.
    let mut wide = envelope(&timestamp(3, NODE_A), "notes", "note-1", "note", "S:x");
    wide.content = vec![0_u8; fgbudget_actual_routes::SYNC_BODY_BYTES];
    let reply = app.sync(&bo, &sync_request(FILE, &group, vec![wide])).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
    let long_note = format!("S:{}", "n".repeat(2 * 1024 * 1024));
    let note = envelope(&timestamp(4, NODE_A), "notes", "note-1", "note", &long_note);
    let stored = app
        .synced(&bo, &sync_request(FILE, &group, vec![note]))
        .await;
    assert_ne!(stored.merkle, "{}");
}

#[tokio::test]
async fn a_file_is_reached_only_by_its_owner_an_admin_or_a_user_it_was_given_to() {
    let app = TestApp::new().await;
    let (ada, bo, cy) = three_users(&app).await;
    let cy_id = app.user_id(&cy).await;
    let (zip, group) = app.uploaded(&bo, FILE).await;
    let forbidden = StatusCode::FORBIDDEN;
    let body = || json!({"fileId": FILE, "name": "Shared"});
    let reader_routes = ["/sync/user-get-key", "/sync/update-user-filename"];
    let owner_routes = [
        "/sync/user-create-key",
        "/sync/reset-user-file",
        "/sync/delete-user-file",
    ];

    // A stranger: every route refuses, and the list does not show the file.
    for route in reader_routes.iter().chain(&owner_routes) {
        let reply = app.post(route, Some(&cy), body()).await;
        assert_eq!(reply.status, forbidden, "{route}");
        assert_eq!(reply.body, DENIED, "{route}");
    }
    let info = "/sync/get-user-file-info";
    assert_text(
        &app.file_get(info, &cy, FILE).await,
        forbidden,
        DENIED,
        "info",
    );
    assert_text(
        &app.download(&cy, FILE).await,
        forbidden,
        DENIED,
        "download",
    );
    let request = sync_request(FILE, &group, Vec::new());
    assert_text(&app.sync(&cy, &request).await, forbidden, DENIED, "sync");
    let upload = app.upload(&cy, FILE, "Taken", Some(&group), zip.clone());
    assert_text(&upload.await, forbidden, DENIED, "upload");
    let list = app.get("/sync/list-user-files", Some(&cy)).await;
    assert_eq!(list.body, r#"{"status":"ok","data":[]}"#);

    // Given the file, cy reads, syncs, uploads and renames it; only its owner ends it.
    let grant = json!({"fileId": FILE, "userId": cy_id});
    let granted = app.post("/admin/access", Some(&bo), grant).await;
    assert_eq!(granted.status, StatusCode::OK, "{}", granted.body);
    assert_eq!(app.file_get(info, &cy, FILE).await.status, StatusCode::OK);
    assert_eq!(app.download(&cy, FILE).await.status, StatusCode::OK);
    app.synced(&cy, &request).await;
    let upload = app.upload(&cy, FILE, "Household", Some(&group), zip).await;
    assert_eq!(upload.status, StatusCode::OK, "{}", upload.text());
    for route in reader_routes {
        let reply = app.post(route, Some(&cy), body()).await;
        assert_eq!(reply.status, StatusCode::OK, "{route}: {}", reply.body);
    }
    for route in owner_routes {
        let reply = app.post(route, Some(&cy), body()).await;
        assert_eq!(reply.status, forbidden, "{route}");
        assert_eq!(reply.body, DENIED, "{route}");
    }
    let list = app.get("/sync/list-user-files", Some(&cy)).await.json();
    assert_eq!(list["data"][0]["name"], "Shared");
    // An upload by a user the file was given to does not take it over.
    assert_ne!(list["data"][0]["owner"], cy_id.as_str());
    let users = list["data"][0]["usersWithAccess"].as_array().unwrap();
    let names: Vec<&str> = users
        .iter()
        .map(|user| user["userName"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["cy", "bo"]);
    assert_eq!(users[0]["owner"], false);
    assert_eq!(users[1]["owner"], true);

    // An admin sees and ends any file.
    let list = app.get("/sync/list-user-files", Some(&ada)).await.json();
    assert_eq!(list["data"][0]["fileId"], FILE);
    let reset = app.post("/sync/reset-user-file", Some(&ada), body()).await;
    assert_eq!(reset.body, OK);
    let deleted = app.post("/sync/delete-user-file", Some(&ada), body()).await;
    assert_eq!(deleted.body, OK);
}

#[tokio::test]
async fn a_read_only_key_reads_files_and_changes_nothing() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (zip, group) = app.uploaded(&bo, FILE).await;
    let new_key = json!({"data": {"name": "reader", "read_only": true}});
    let minted = app.post("/api/v1/api-keys", Some(&bo), new_key).await;
    assert_eq!(minted.status, StatusCode::CREATED, "{}", minted.body);
    let key = minted.json()["data"]["secret"].as_str().unwrap().to_owned();

    let list = app.get("/sync/list-user-files", Some(&key)).await.json();
    assert_eq!(list["data"][0]["fileId"], FILE);
    let info = app.file_get("/sync/get-user-file-info", &key, FILE).await;
    assert_eq!(info.json()["data"]["groupId"], group.as_str());
    let download = app.download(&key, FILE).await;
    assert_eq!(download.status, StatusCode::OK);
    assert!(download.body == zip);

    let read_only = r#"{"status":"error","reason":"forbidden","details":"api-key-read-only"}"#;
    let forbidden = StatusCode::FORBIDDEN;
    let upload = app.upload(&key, FILE, "Household", Some(&group), zip.clone());
    assert_text(&upload.await, forbidden, read_only, "upload");
    let message = account_named(&timestamp(1, NODE_A), FIRST, "Savings");
    let request = sync_request(FILE, &group, vec![message]);
    assert_text(
        &app.sync(&key, &request).await,
        forbidden,
        read_only,
        "sync",
    );
    for route in [
        "/sync/update-user-filename",
        "/sync/delete-user-file",
        "/sync/reset-user-file",
        "/sync/user-get-key",
        "/sync/user-create-key",
    ] {
        let body = json!({"fileId": FILE, "name": "Changed"});
        let reply = app.post(route, Some(&key), body).await;
        assert_eq!(reply.status, forbidden, "{route}");
        assert_eq!(reply.body, read_only, "{route}");
    }
    // Nothing changed: the file is as uploaded, under its name, with an empty log.
    let list = app.get("/sync/list-user-files", Some(&bo)).await.json();
    assert_eq!(list["data"][0]["name"], "Household");
    let log = app
        .synced(&bo, &sync_request(FILE, &group, Vec::new()))
        .await;
    assert!(log.messages.is_empty());
}

#[tokio::test]
async fn an_id_that_would_leave_the_data_directory_is_refused_everywhere() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let zip = budget_zip().await;
    let bad = StatusCode::BAD_REQUEST;
    let escapes = [
        "..",
        "../escape",
        "../../escape",
        "a/b",
        "a\\b",
        "/absolute",
        "dot.ted",
        "%2e%2e%2fescape",
        "nul\u{0}l",
    ];
    for id in escapes {
        if !id.contains('\0') {
            let upload = app.upload(&bo, id, "Household", None, zip.clone()).await;
            assert_text(&upload, bad, "invalid fileId", id);
            assert_text(&app.download(&bo, id).await, bad, "invalid fileId", id);
            let info = app.file_get("/sync/get-user-file-info", &bo, id).await;
            assert_text(&info, bad, "invalid fileId", id);
        }
        let request = sync_request(id, "group-1", Vec::new());
        assert_text(&app.sync(&bo, &request).await, bad, "invalid fileId", id);
        for route in ["/sync/delete-user-file", "/sync/reset-user-file"] {
            let reply = app.post(route, Some(&bo), json!({"fileId": id})).await;
            assert_eq!(reply.body, "invalid fileId", "{route} {id:?}");
        }
        assert!(FileId::parse(id).is_err(), "{id:?}");
    }
    // A group id is never a path, and is held to the same shape.
    let upload = Request::post("/sync/upload-user-file")
        .header("x-actual-token", &bo)
        .header("x-actual-file-id", FILE)
        .header("x-actual-name", "Household")
        .header("x-actual-group-id", "../escape");
    let reply = app.send_raw(upload.body(Body::from(zip)).unwrap()).await;
    assert_text(&reply, bad, "invalid groupId", "group id");
    // Nothing was written, inside the data directory or beside it.
    assert!(!app.data_dir().join("budgets").exists());
    assert!(!app.data_dir().join("escape").exists());
    assert!(!app.data_dir().parent().unwrap().join("escape").exists());
}

#[tokio::test]
async fn an_encrypted_file_is_refused_however_it_says_so() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let bad = StatusCode::BAD_REQUEST;
    let request = Request::post("/sync/upload-user-file")
        .header("x-actual-token", &bo)
        .header("x-actual-file-id", FILE)
        .header("x-actual-name", "Household")
        .header("x-actual-encrypt-meta", r#"{"keyId":"key-1"}"#);
    let body = Body::from(budget_zip().await);
    let reply = app.send_raw(request.body(body).unwrap()).await;
    assert_text(
        &reply,
        bad,
        "encryption-not-supported",
        "encrypt-meta header",
    );

    let mut metadata = Metadata::new("invented-budget-1a2b3c4", "Invented");
    metadata.encrypt_key_id = Some("key-1".to_owned());
    let keyed = zip_with(metadata).await;
    let reply = app.upload(&bo, FILE, "Household", None, keyed).await;
    assert_text(&reply, bad, "encryption-not-supported", "metadata key id");

    let list = app.get("/sync/list-user-files", Some(&bo)).await;
    assert_eq!(list.body, r#"{"status":"ok","data":[]}"#);
    assert!(
        !app.data_dir()
            .join("budgets")
            .join(FILE)
            .join("blob.zip")
            .exists()
    );
}

#[tokio::test]
async fn a_live_copy_left_behind_by_a_crash_is_repaired_by_the_next_request() {
    let mut app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (zip, group) = app.uploaded(&bo, FILE).await;
    // The log holds a message the live copy never applied, and the blob still counts as
    // current: the server stopped right after the log's commit.
    let first = account_named(&timestamp(1, NODE_A), FIRST, "Savings");
    log_only(&app, &group, &first).await;
    app.restart();
    let download = app.download(&bo, FILE).await;
    assert!(download.body != zip, "the stale blob was served");
    let file = Downloaded::open(&download.body).await;
    assert_eq!(file.account_name(FIRST).await.as_deref(), Some("Savings"));
    assert_eq!(file.logged().await, 1);

    // The same with the copy open before the stop, and a sync as the request that repairs.
    let second = account_named(&timestamp(2, NODE_A), SECOND, "Checking");
    log_only(&app, &group, &second).await;
    app.restart();
    let from_b = sync_request(FILE, &group, Vec::new());
    let answer = app.synced(&bo, &from_b).await;
    assert_eq!(answer.messages, [first.clone(), second.clone()]);
    let file = Downloaded::open(&app.download(&bo, FILE).await.body).await;
    assert_eq!(file.account_name(SECOND).await.as_deref(), Some("Checking"));
    assert_eq!(file.clock().await.merkle.root_hash(), root_hash(&answer));
}

#[tokio::test]
async fn a_cancelled_push_leaves_its_open_copy_for_an_empty_sync_to_repair() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (_, group) = app.uploaded(&bo, FILE).await;
    let id = FileId::parse(FILE).unwrap();
    let mut lease = app.state.budgets.lock(&id).await;
    let file = find_file(&app.db, FILE).await.unwrap().unwrap();
    lease.budget(&file, NOW).await.unwrap();
    lease.log_will_change().await;
    let message = account_named(&timestamp(1, NODE_A), FIRST, "Savings");
    log_only(&app, &group, &message).await;
    drop(lease);

    let reply = app
        .synced(&bo, &sync_request(FILE, &group, Vec::new()))
        .await;
    assert_eq!(reply.messages, [message]);
    let copy = Downloaded::open(&app.download(&bo, FILE).await.body).await;
    assert_eq!(copy.account_name(FIRST).await.as_deref(), Some("Savings"));
    assert_eq!(copy.clock().await.merkle.root_hash(), root_hash(&reply));
}

#[tokio::test]
async fn an_empty_sync_creates_or_canonicalizes_a_missing_or_unpruned_trie_and_refuses_corruption()
{
    use fgbudget_orm::sync_merkle;
    use sea_orm::{ActiveModelTrait, ActiveValue::Set, EntityTrait};

    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (_, group) = app.uploaded(&bo, FILE).await;
    let request = sync_request(FILE, &group, Vec::new());
    sync_merkle::Entity::delete_by_id(group.as_str())
        .exec(&app.db)
        .await
        .unwrap();
    assert_eq!(app.synced(&bo, &request).await.merkle, "{}");

    let stored = sync_merkle::Entity::find_by_id(group.as_str())
        .one(&app.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.merkle, "{}");
    let mut row: sync_merkle::ActiveModel = stored.into();
    row.merkle = Set(r#"{"0":{"hash":1},"1":{"hash":2},"2":{"hash":4},"hash":7}"#.into());
    row.update(&app.db).await.unwrap();
    let pruned = r#"{"1":{"hash":2},"2":{"hash":4},"hash":7}"#;
    assert_eq!(app.synced(&bo, &request).await.merkle, pruned);
    let stored = sync_merkle::Entity::find_by_id(group.as_str())
        .one(&app.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.merkle, pruned);
    let mut row: sync_merkle::ActiveModel = stored.into();
    row.merkle = Set("{".into());
    row.update(&app.db).await.unwrap();
    assert_eq!(
        app.sync(&bo, &request).await.status,
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

#[tokio::test]
async fn a_live_copy_that_is_lost_or_damaged_is_built_again_from_the_blob_and_the_log() {
    let mut app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (_zip, group) = app.uploaded(&bo, FILE).await;
    let first = account_named(&timestamp(1, NODE_A), FIRST, "Savings");
    let second = account_named(&timestamp(2, NODE_A), SECOND, "Checking");
    app.synced(&bo, &sync_request(FILE, &group, vec![first, second]))
        .await;

    let live = app.data_dir().join("budgets").join(FILE).join("live");
    assert!(live.join("db.sqlite").exists());
    app.restart();
    std::fs::remove_dir_all(&live).unwrap();
    let file = Downloaded::open(&app.download(&bo, FILE).await.body).await;
    assert_eq!(file.account_name(FIRST).await.as_deref(), Some("Savings"));
    assert_eq!(file.account_name(SECOND).await.as_deref(), Some("Checking"));
    assert_eq!(file.logged().await, 2);
    assert!(live.join("db.sqlite").exists());

    // Damaged in place, it is rebuilt too.
    app.restart();
    std::fs::write(live.join("db.sqlite"), b"not a database").unwrap();
    let third = account_named(&timestamp(3, NODE_B), "account-3", "Cash");
    app.synced(&bo, &sync_request(FILE, &group, vec![third]))
        .await;
    let file = Downloaded::open(&app.download(&bo, FILE).await.body).await;
    assert_eq!(
        file.account_name("account-3").await.as_deref(),
        Some("Cash")
    );
    assert_eq!(file.logged().await, 3);
}

#[tokio::test]
async fn a_change_the_server_makes_reaches_the_next_sync_and_the_next_download() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (zip, group) = app.uploaded(&bo, FILE).await;
    let row = find_file(&app.db, FILE).await.unwrap().unwrap();
    let change = Change::Insert {
        table: "accounts".to_owned(),
        id: FIRST.to_owned(),
        columns: vec![
            (
                "name".to_owned(),
                Value::String("From the server".to_owned()),
            ),
            ("offbudget".to_owned(), Value::Number(0.0)),
        ],
    };
    let emitted = {
        let id = FileId::parse(FILE).unwrap();
        let mut lease = app.state.budgets.lock(&id).await;
        lease.emit(&row, &[change], NOW).await.unwrap()
    };
    assert_eq!(emitted.len(), 2);

    let answer = app
        .synced(&bo, &sync_request(FILE, &group, Vec::new()))
        .await;
    assert_eq!(answer.messages.len(), 2);
    let name: Message = decode(&answer.messages[0].content).unwrap();
    let sent = (
        name.dataset.as_str(),
        name.row.as_str(),
        name.column.as_str(),
    );
    assert_eq!(sent, ("accounts", FIRST, "name"));
    assert_eq!(name.value, "S:From the server");
    // Stamped by the server's own node, which is neither client's.
    let node = &answer.messages[0].timestamp[30..];
    assert!(
        node != NODE_A && node != NODE_B && node.len() == 16,
        "{node}"
    );

    let download = app.download(&bo, FILE).await;
    assert!(download.body != zip);
    let file = Downloaded::open(&download.body).await;
    let found = file.account_name(FIRST).await;
    assert_eq!(found.as_deref(), Some("From the server"));
    assert_eq!(file.logged().await, 2);
    assert_eq!(file.clock().await.merkle.root_hash(), root_hash(&answer));
}

#[tokio::test]
async fn syncs_and_api_writes_racing_on_one_budget_leave_the_log_and_the_copy_agreeing() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let (zip, group) = app.uploaded(&bo, FILE).await;
    let account = |n: u8| format!("7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5d{n:02}");
    let payees = format!("/payees?budget={FILE}");
    // A client's sync: one new account, stamped by the client.
    let sync = |n: u8| {
        let stamp = timestamp(n, NODE_A);
        let message = account_named(&stamp, &account(n), &format!("Synced {n}"));
        let request = sync_request(FILE, &group, vec![message]);
        let (app, bo) = (&app, &bo);
        async move { app.synced(bo, &request).await.messages.len() }
    };
    // A write of the web UI: one new payee, stamped by the server.
    let write = |n: u8| {
        let data = json!({ "name": format!("Payee {n}") });
        let (app, bo, payees) = (&app, &bo, &payees);
        async move { app.api_made(payees, bo, data).await }
    };
    tokio::join!(
        sync(1),
        write(1),
        sync(2),
        write(2),
        sync(3),
        write(3),
        sync(4),
        write(4)
    );

    // Every message is in the log once, and the copy a client downloads holds exactly the log.
    let answer = app
        .synced(&bo, &sync_request(FILE, &group, Vec::new()))
        .await;
    let mut stamps: Vec<&str> = answer
        .messages
        .iter()
        .map(|m| m.timestamp.as_str())
        .collect();
    stamps.dedup();
    assert_eq!(stamps.len(), answer.messages.len());
    assert!(answer.messages.len() >= 8, "{}", answer.messages.len());
    let download = app.download(&bo, FILE).await;
    assert!(download.body != zip, "the stale blob was served");
    let file = Downloaded::open(&download.body).await;
    assert_eq!(file.logged().await, answer.messages.len() as u64);
    assert_eq!(file.clock().await.merkle.root_hash(), root_hash(&answer));
    let listed = app.api_get(&payees, &bo).await;
    for n in 1..=4 {
        let name = file.account_name(&account(n)).await;
        assert_eq!(name, Some(format!("Synced {n}")));
        find(&listed, "name", &format!("Payee {n}"));
    }
}
