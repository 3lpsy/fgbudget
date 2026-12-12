//! The file routes of `/sync` through the real router: a file's whole life, and every refusal
//! as upstream words it.

use crate::support::budget::{
    Downloaded, FILE_TYPE, NODE_A, account_named, budget_zip, sync_request, timestamp,
};
use crate::support::{RawReply, TestApp, three_users};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use fgbudget_hlc::Timestamp;
use fgbudget_merkle::Trie;
use serde_json::json;

const FILE: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e01";
const ACCOUNT: &str = "7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c01";
const OK: &str = r#"{"status":"ok"}"#;
const TEXT: &str = "text/html; charset=utf-8";

/// A refusal worded as a bare string, the way Express sends one.
fn assert_text(reply: &RawReply, status: StatusCode, text: &str, case: &str) {
    assert_eq!(reply.status, status, "{case}: {}", reply.text());
    assert_eq!(reply.text(), text, "{case}");
    assert_eq!(reply.headers["content-type"], TEXT, "{case}");
}

fn trie_of(timestamps: &[&str]) -> Trie {
    let mut trie = Trie::default();
    for timestamp in timestamps {
        trie.insert(&timestamp.parse::<Timestamp>().unwrap());
    }
    trie.prune();
    trie
}

#[tokio::test]
async fn a_file_lives_from_upload_through_sync_reset_and_rename_to_delete() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let bo_id = app.user_id(&bo).await;
    let (zip, group) = app.uploaded(&bo, FILE).await;

    let users =
        format!(r#"[{{"userId":"{bo_id}","displayName":"Bo","userName":"bo","owner":true}}]"#);
    let list = app.get("/sync/list-user-files", Some(&bo)).await;
    assert_eq!(
        list.body,
        format!(
            r#"{{"status":"ok","data":[{{"deleted":0,"fileId":"{FILE}","groupId":"{group}","name":"Household","encryptKeyId":null,"owner":"{bo_id}","usersWithAccess":{users}}}]}}"#
        )
    );
    let info = app.file_get("/sync/get-user-file-info", &bo, FILE).await;
    assert_eq!(
        info.text(),
        format!(
            r#"{{"status":"ok","data":{{"deleted":0,"fileId":"{FILE}","groupId":"{group}","name":"Household","encryptMeta":null,"usersWithAccess":{users}}}}}"#
        )
    );

    // Nothing has changed since the upload: the blob comes back byte for byte.
    let download = app.download(&bo, FILE).await;
    assert_eq!(download.status, StatusCode::OK);
    let disposition = format!("attachment;filename={FILE}");
    assert_eq!(download.headers["content-disposition"], disposition);
    assert_eq!(download.headers["content-type"], "application/octet-stream");
    assert!(
        download.body == zip,
        "an unchanged file is the uploaded blob"
    );

    // Node A's message is stored; its own new message does not come back.
    let first = timestamp(1, NODE_A);
    let from_a = sync_request(
        FILE,
        &group,
        vec![account_named(&first, ACCOUNT, "Savings")],
    );
    let answer = app.synced(&bo, &from_a).await;
    assert!(
        answer.messages.is_empty(),
        "node A got its own message back"
    );
    let merkle = trie_of(&[&first]).to_json().unwrap();
    assert_eq!(answer.merkle, merkle);
    // Node B has synced nothing and receives the message exactly as A sent it.
    let from_b = sync_request(FILE, &group, Vec::new());
    let answer = app.synced(&bo, &from_b).await;
    assert_eq!(answer.messages, from_a.messages);
    assert_eq!(answer.merkle, merkle);
    // A timestamp the log holds is dropped and does not enter the trie twice.
    let repeat = sync_request(FILE, &group, vec![account_named(&first, ACCOUNT, "Other")]);
    let answer = app.synced(&bo, &repeat).await;
    assert_eq!(answer.messages, from_a.messages);
    assert_eq!(answer.merkle, merkle);

    // The download is now packed by the server, with A's row and a clock that agrees.
    let download = app.download(&bo, FILE).await;
    assert!(download.body != zip, "a changed file is still the old blob");
    let file = Downloaded::open(&download.body).await;
    assert_eq!(file.account_name(ACCOUNT).await.as_deref(), Some("Savings"));
    assert_eq!(file.logged().await, 1);
    let clock = file.clock().await;
    assert_eq!(clock.merkle.root_hash(), trie_of(&[&first]).root_hash());
    let synced_to = file.metadata.last_synced_timestamp.as_deref();
    assert_eq!(synced_to, Some(clock.timestamp.to_string().as_str()));
    assert_eq!(file.metadata.reset_clock, Some(true));

    // A reset ends the group: no sync until an upload starts a new one.
    let body = json!({"fileId": FILE});
    let reset = app.post("/sync/reset-user-file", Some(&bo), body.clone());
    assert_eq!(reset.await.body, OK);
    let stale = app.sync(&bo, &from_b).await;
    assert_text(
        &stale,
        StatusCode::BAD_REQUEST,
        "file-needs-upload",
        "after reset",
    );
    let info = app.file_get("/sync/get-user-file-info", &bo, FILE).await;
    assert_eq!(info.json()["data"]["groupId"], json!(null));
    let held = app.upload(&bo, FILE, "Household", Some(&group), zip.clone());
    assert_text(
        &held.await,
        StatusCode::BAD_REQUEST,
        "file-has-reset",
        "stale upload",
    );
    let again = app.upload(&bo, FILE, "Household", None, zip.clone()).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text());
    let new_group = again.json()["groupId"].as_str().unwrap().to_owned();
    assert_ne!(new_group, group);
    let stale = app.sync(&bo, &from_b).await;
    assert_text(
        &stale,
        StatusCode::BAD_REQUEST,
        "file-has-reset",
        "old group",
    );
    // The new group starts empty: the old log did not survive the reset.
    let request = sync_request(FILE, &new_group, Vec::new());
    let fresh = app.synced(&bo, &request).await;
    assert!(fresh.messages.is_empty());
    assert_eq!(fresh.merkle, "{}");

    let rename = json!({"fileId": FILE, "name": "Renamed"});
    let renamed = app.post("/sync/update-user-filename", Some(&bo), rename);
    assert_eq!(renamed.await.body, OK);
    let list = app.get("/sync/list-user-files", Some(&bo)).await.json();
    assert_eq!(list["data"][0]["name"], "Renamed");

    let deleted = app.post("/sync/delete-user-file", Some(&bo), body.clone());
    assert_eq!(deleted.await.body, OK);
    let list = app.get("/sync/list-user-files", Some(&bo)).await;
    assert_eq!(list.body, r#"{"status":"ok","data":[]}"#);
    let gone = app.download(&bo, FILE).await;
    assert_text(
        &gone,
        StatusCode::BAD_REQUEST,
        "User or file not found",
        "download",
    );
    let gone = app
        .sync(&bo, &sync_request(FILE, &new_group, Vec::new()))
        .await;
    assert_text(&gone, StatusCode::BAD_REQUEST, "file-not-found", "sync");
    let gone = app.file_get("/sync/get-user-file-info", &bo, FILE).await;
    assert_eq!(gone.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        gone.text(),
        r#"{"status":"error","reason":"file-not-found"}"#
    );
    // A tombstone's id is not taken over by a new upload.
    let reuse = app.upload(&bo, FILE, "Household", None, zip).await;
    assert_text(
        &reuse,
        StatusCode::BAD_REQUEST,
        "file-not-found",
        "tombstone upload",
    );
}

#[tokio::test]
async fn the_json_file_routes_refuse_as_upstream_words_it() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    app.uploaded(&bo, FILE).await;
    // (route, what a file that does not exist is told)
    let routes = [
        ("/sync/user-get-key", "file-not-found"),
        ("/sync/user-create-key", "file-not-found"),
        ("/sync/reset-user-file", "User or file not found"),
        ("/sync/update-user-filename", "file-not-found"),
        ("/sync/delete-user-file", "file-not-found"),
    ];
    for (route, missing) in routes {
        let unknown = json!({"fileId": "non-existent-file-id", "name": "x"});
        let reply = app.post(route, Some(&bo), unknown).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{route}");
        assert_eq!(reply.body, missing, "{route}");
        assert_eq!(reply.headers["content-type"], TEXT, "{route}");
        for bad in [json!("budget@2026"), json!(7), json!(["x"])] {
            let reply = app.post(route, Some(&bo), json!({"fileId": bad})).await;
            assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{route}");
            assert_eq!(reply.body, "invalid fileId", "{route}");
        }
    }
    // Only delete asks for the id before anything else.
    for body in [json!({}), json!({"fileId": ""}), json!({"fileId": null})] {
        let reply = app.post("/sync/delete-user-file", Some(&bo), body).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
        let expected = json!({"details": "fileId-required", "reason": "unprocessable-entity", "status": "error"});
        assert_eq!(reply.json(), expected);
    }
    let reply = app
        .post("/sync/reset-user-file", Some(&bo), json!({}))
        .await;
    assert_eq!(reply.body, "invalid fileId");

    // No file has a key, and none can be given one.
    let body = json!({"fileId": FILE});
    let key = app
        .post("/sync/user-get-key", Some(&bo), body.clone())
        .await;
    assert_eq!(
        key.body,
        r#"{"status":"ok","data":{"id":null,"salt":null,"test":null}}"#
    );
    let create = json!({"fileId": FILE, "keyId": "k1", "keySalt": "s", "testContent": "t"});
    let reply = app.post("/sync/user-create-key", Some(&bo), create).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.body, "encryption-not-supported");

    // A rename without a name changes nothing; a name that is not text is refused.
    let unnamed = app.post("/sync/update-user-filename", Some(&bo), body);
    assert_eq!(unnamed.await.body, OK);
    let odd = json!({"fileId": FILE, "name": 7});
    let reply = app.post("/sync/update-user-filename", Some(&bo), odd).await;
    assert_eq!(reply.body, "invalid name");
    let list = app.get("/sync/list-user-files", Some(&bo)).await.json();
    assert_eq!(list["data"][0]["name"], "Household");
}

#[tokio::test]
async fn the_header_file_routes_refuse_as_upstream_words_it() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let bad = StatusCode::BAD_REQUEST;

    let get = |path: &'static str| Request::get(path).header("x-actual-token", &bo);
    let request = get("/sync/download-user-file").body(Body::empty()).unwrap();
    let reply = app.send_raw(request).await;
    assert_text(
        &reply,
        bad,
        "Single file ID is required",
        "download without an id",
    );
    let reply = app.download(&bo, "budget@2026").await;
    assert_text(&reply, bad, "invalid fileId", "download with a bad id");
    let reply = app.download(&bo, "non-existent-file-id").await;
    assert_text(&reply, bad, "User or file not found", "download of nothing");

    let request = get("/sync/get-user-file-info").body(Body::empty()).unwrap();
    let reply = app.send_raw(request).await;
    assert_text(&reply, bad, "invalid fileId", "info without an id");
    let info = "/sync/get-user-file-info";
    let reply = app.file_get(info, &bo, "budget@2026").await;
    assert_text(&reply, bad, "invalid fileId", "info with a bad id");
    let reply = app.file_get(info, &bo, "non-existent-file-id").await;
    assert_eq!(reply.status, bad);
    assert_eq!(
        reply.json(),
        json!({"status": "error", "reason": "file-not-found"})
    );

    // An upload, with one header wrong at a time.
    let zip = budget_zip().await;
    let upload = |headers: &[(&str, &str)]| {
        let mut request = Request::post("/sync/upload-user-file")
            .header("x-actual-token", &bo)
            .header("content-type", FILE_TYPE);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        app.send_raw(request.body(Body::from(zip.clone())).unwrap())
    };
    let (name, id) = (("x-actual-name", "Household"), ("x-actual-file-id", FILE));
    let cases: [(&[(&str, &str)], &str); 9] = [
        (&[id], "single x-actual-name is required"),
        (&[name, name, id], "single x-actual-name is required"),
        (&[name], "fileId is required"),
        (
            &[name, ("x-actual-file-id", "budget@2026")],
            "invalid fileId",
        ),
        (
            &[name, id, ("x-actual-group-id", "group@1")],
            "invalid groupId",
        ),
        (
            &[name, id, ("x-actual-format", "2"), ("x-actual-format", "2")],
            "Duplicate headers encountered for key x-actual-format",
        ),
        (
            &[
                name,
                id,
                ("x-actual-encrypt-meta", "{}"),
                ("x-actual-encrypt-meta", "{}"),
            ],
            "Duplicate headers encountered for key x-actual-encrypt-meta",
        ),
        (
            &[name, id, ("x-actual-format", "two")],
            "invalid x-actual-format",
        ),
        (&[("x-actual-name", "%ff"), id], "invalid x-actual-name"),
    ];
    for (headers, expected) in cases {
        assert_text(&upload(headers).await, bad, expected, expected);
    }
    let list = app.get("/sync/list-user-files", Some(&bo)).await;
    assert_eq!(list.body, r#"{"status":"ok","data":[]}"#);

    // The name travels percent-encoded, and a file uploaded in an old format cannot sync.
    let old = [
        ("x-actual-name", "Caf%C3%A9%20budget"),
        id,
        ("x-actual-format", "1"),
    ];
    let reply = upload(&old).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.text());
    let group = reply.json()["groupId"].as_str().unwrap().to_owned();
    let list = app.get("/sync/list-user-files", Some(&bo)).await.json();
    assert_eq!(list["data"][0]["name"], "Caf\u{e9} budget");
    let reply = app.sync(&bo, &sync_request(FILE, &group, Vec::new())).await;
    assert_text(&reply, bad, "file-old-version", "sync of an old format");
}

#[tokio::test]
async fn an_upload_that_is_not_a_budget_file_is_refused_and_nothing_is_stored() {
    let app = TestApp::new().await;
    let (_ada, bo, _cy) = three_users(&app).await;
    let bad = StatusCode::BAD_REQUEST;
    // Two megabytes: past the JSON limit, within the upload route's own.
    let garbage = vec![0x5a_u8; 2 * 1024 * 1024];
    let reply = app.upload(&bo, FILE, "Household", None, garbage).await;
    assert_text(&reply, bad, "invalid-budget-file", "garbage upload");
    let reply = app.upload(&bo, FILE, "Household", None, Vec::new()).await;
    assert_text(&reply, bad, "invalid-budget-file", "empty upload");
    let list = app.get("/sync/list-user-files", Some(&bo)).await;
    assert_eq!(list.body, r#"{"status":"ok","data":[]}"#);
    assert!(
        !app.data_dir()
            .join("budgets")
            .join(FILE)
            .join("blob.zip")
            .exists()
    );

    // A sound upload is not replaced by a later one that is refused.
    let (zip, group) = app.uploaded(&bo, FILE).await;
    let reply = app.upload(&bo, FILE, "Broken", Some(&group), b"not a zip".to_vec());
    assert_text(
        &reply.await,
        bad,
        "invalid-budget-file",
        "broken replacement",
    );
    let download = app.download(&bo, FILE).await;
    assert!(download.body == zip, "a refused upload replaced the blob");
    let list = app.get("/sync/list-user-files", Some(&bo)).await.json();
    assert_eq!(list["data"][0]["name"], "Household");

    let over = vec![0_u8; fgbudget_actual_routes::UPLOAD_BODY_BYTES + 1];
    let reply = app.upload(&bo, FILE, "Household", Some(&group), over).await;
    assert_eq!(reply.status, StatusCode::PAYLOAD_TOO_LARGE);
}
