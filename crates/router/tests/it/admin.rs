use crate::support::{TestApp, ada};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

const PERMISSION: &str =
    r#"{"status":"error","reason":"forbidden","details":"permission-not-found"}"#;
const FILE_DENIED: &str = r#"{"status":"error","reason":"file-denied","details":"You don't have permissions over this file"}"#;

fn refusal(reason: &str, details: &str) -> String {
    format!(r#"{{"status":"error","reason":"{reason}","details":"{details}"}}"#)
}

/// An owner, and a second user of the given role an admin made and who then signed in.
async fn two_users(app: &TestApp, role: &str) -> (String, String, String) {
    let owner = app.sign_in(ada()).await;
    let new = json!({"userName": "bo", "displayName": "Bo", "role": role, "enabled": true});
    let created = app.post("/admin/users", Some(&owner), new).await;
    assert_eq!(created.status, StatusCode::OK, "{}", created.body);
    let id = created.json()["data"]["id"].as_str().unwrap().to_owned();
    let token = app
        .sign_in(json!({"sub": "77aa", "preferred_username": "bo"}))
        .await;
    (owner, token, id)
}

#[tokio::test]
async fn an_admin_manages_users_and_the_role_they_chose_is_kept() {
    let app = TestApp::new().await;
    let (owner, bo, bo_id) = two_users(&app, "ADMIN").await;
    let owner_id = app.user_id(&owner).await;

    // Upstream drops the role on create; fgbudget stores it.
    let users = app.get("/admin/users/", Some(&bo)).await;
    assert_eq!(
        users.json(),
        json!([
            {"id": owner_id, "userName": "ada", "displayName": "Ada Example", "enabled": true, "owner": true, "role": "ADMIN"},
            {"id": bo_id, "userName": "bo", "displayName": "Bo", "enabled": true, "owner": false, "role": "ADMIN"},
        ])
    );

    let post = |body: Value| app.post("/admin/users", Some(&owner), body);
    let cases = [
        (
            json!({"role": "BASIC"}),
            refusal("user-cant-be-empty", "Username cannot be empty"),
        ),
        (
            json!({"userName": "cy"}),
            refusal("role-cant-be-empty", "Role cannot be empty"),
        ),
        (
            json!({"userName": "cy", "role": "ROOT"}),
            refusal("role-does-not-exists", "Selected role does not exist"),
        ),
        (
            json!({"userName": "bo", "role": "BASIC"}),
            refusal("user-already-exists", "User bo already exists"),
        ),
    ];
    for (body, expected) in cases {
        let reply = post(body).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.body, expected);
    }

    let patch = |body: Value| app.json(Method::PATCH, "/admin/users", Some(&owner), body);
    let demoted = json!({"id": bo_id, "userName": "bo", "role": "BASIC", "enabled": true});
    let reply = patch(demoted).await;
    assert_eq!(
        reply.body,
        format!(r#"{{"status":"ok","data":{{"id":"{bo_id}"}}}}"#)
    );
    let missing = json!({"id": "no-such-user", "userName": "cy", "role": "BASIC"});
    let reply = patch(missing).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.body,
        refusal(
            "cannot-find-user-to-update",
            "Cannot find user cy to update"
        )
    );
    // The owner stays an enabled admin: nothing else could let an admin back in.
    let owner_demoted =
        json!({"id": owner_id, "userName": "ada", "role": "BASIC", "enabled": true});
    let reply = patch(owner_demoted).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.json()["reason"], "owner-cant-be-changed");

    // Demoted, bo may still list users and nothing else here.
    assert_eq!(
        app.get("/admin/users", Some(&bo)).await.status,
        StatusCode::OK
    );
    let new = json!({"userName": "cy", "role": "BASIC"});
    let reply = app.post("/admin/users", Some(&bo), new).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.body, PERMISSION);
    let reply = app.json(
        Method::DELETE,
        "/admin/users",
        Some(&bo),
        json!({"ids": [owner_id]}),
    );
    assert_eq!(reply.await.body, PERMISSION);
}

#[tokio::test]
async fn deleting_a_user_hands_their_files_to_the_owner() {
    let app = TestApp::new().await;
    let (owner, bo, bo_id) = two_users(&app, "BASIC").await;
    let owner_id = app.user_id(&owner).await;
    app.file("file-1", &bo_id).await;

    let delete = |ids: Value| app.json(Method::DELETE, "/admin/users", Some(&owner), ids);
    // The owner is skipped, and an id that names nobody deletes nothing.
    for ids in [json!([owner_id]), json!(["no-such-user"])] {
        let reply = delete(json!({"ids": ids})).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.body, refusal("not-all-deleted", ""));
    }
    let reply = delete(json!({"ids": [bo_id]})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(
        reply.body,
        r#"{"status":"ok","data":{"someDeletionsFailed":false}}"#
    );

    assert_eq!(
        app.get("/account/validate", Some(&bo)).await.status,
        StatusCode::UNAUTHORIZED
    );
    let access = app
        .get("/admin/access/users?fileId=file-1", Some(&owner))
        .await
        .json();
    assert_eq!(access.as_array().unwrap().len(), 1);
    assert_eq!(access[0]["owner"], 1);
}

#[tokio::test]
async fn a_files_owner_or_an_admin_shares_it_and_nobody_else() {
    let app = TestApp::new().await;
    let (owner, bo, bo_id) = two_users(&app, "BASIC").await;
    let owner_id = app.user_id(&owner).await;
    app.file("file-1", &owner_id).await;

    // Not the owner, not an admin: refused the same way whether or not the file exists.
    for file in ["file-1", "no-such-file"] {
        let list = app
            .get(&format!("/admin/access?fileId={file}"), Some(&bo))
            .await;
        assert_eq!(list.status, StatusCode::FORBIDDEN);
        assert_eq!(list.body, PERMISSION);
        let grant = json!({"fileId": file, "userId": bo_id});
        let reply = app.post("/admin/access", Some(&bo), grant).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.body, FILE_DENIED);
        let path = format!("/admin/access/users?fileId={file}");
        assert_eq!(app.get(&path, Some(&bo)).await.body, FILE_DENIED);
    }
    let reply = app
        .get("/admin/access?fileId=no-such-file", Some(&owner))
        .await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
    assert_eq!(
        reply.body,
        refusal("invalid-file-id", "File not found at server")
    );

    let grant = |user: Value| {
        app.post(
            "/admin/access/",
            Some(&owner),
            json!({"fileId": "file-1", "userId": user}),
        )
    };
    let reply = grant(json!(bo_id)).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    assert_eq!(reply.body, r#"{"status":"ok","data":{}}"#);
    let cases = [
        (
            json!(bo_id),
            refusal("user-already-have-access", "User already have access"),
        ),
        (
            json!(""),
            refusal("user-cant-be-empty", "User cannot be empty"),
        ),
        // Upstream fails with a 500 here.
        (
            json!("no-such-user"),
            refusal("user-not-found", "User not found"),
        ),
    ];
    for (user, expected) in cases {
        let reply = grant(user).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.body, expected);
    }

    let list = app.get("/admin/access?fileId=file-1", Some(&owner)).await;
    assert_eq!(
        list.json(),
        json!([{"userId": bo_id, "userName": "bo", "owner": owner_id, "displayName": "Bo"}])
    );
    let candidates = app
        .get("/admin/access/users?fileId=file-1", Some(&owner))
        .await
        .json();
    let bo_row = candidates
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["userId"] == bo_id);
    assert_eq!(bo_row.unwrap()["haveAccess"], 1);
    assert_eq!(bo_row.unwrap()["owner"], 0);

    let revoke = |ids: Value| {
        let path = "/admin/access?fileId=file-1";
        app.json(Method::DELETE, path, Some(&owner), json!({"ids": ids}))
    };
    assert_eq!(revoke(json!([bo_id])).await.status, StatusCode::OK);
    let again = revoke(json!([bo_id])).await;
    assert_eq!(again.body, refusal("not-all-deleted", ""));
}

#[tokio::test]
async fn ownership_moves_only_to_a_user_who_exists() {
    let app = TestApp::new().await;
    let (owner, bo, bo_id) = two_users(&app, "BASIC").await;
    let owner_id = app.user_id(&owner).await;
    app.file("file-1", &owner_id).await;
    let path = "/admin/access/transfer-ownership/";

    // Upstream means to refuse this and does not.
    let unknown = json!({"fileId": "file-1", "newUserId": "no-such-user"});
    let reply = app.post(path, Some(&owner), unknown).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.body,
        refusal("new-user-not-found", "New user not found")
    );
    let empty = app
        .post(path, Some(&owner), json!({"fileId": "file-1"}))
        .await;
    assert_eq!(
        empty.body,
        refusal("user-cant-be-empty", "Username cannot be empty")
    );
    let theft = json!({"fileId": "file-1", "newUserId": bo_id});
    assert_eq!(
        app.post(path, Some(&bo), theft.clone()).await.body,
        FILE_DENIED
    );

    let reply = app.post(path, Some(&owner), theft).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    // The new owner now administers the file without being an admin.
    let list = app.get("/admin/access?fileId=file-1", Some(&bo)).await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body, "[]");
}
