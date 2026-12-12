//! A declared budget through the real router: clients must not be able to tell it from one a
//! client created and uploaded.

use crate::support::budget::{Downloaded, sync_request};
use crate::support::{TestApp, ada};
use axum::http::StatusCode;
use fgbudget_actual_orm::{account, category};
use fgbudget_declared::{Declarations, Target, apply, file_id};
use fgbudget_extractors::ScopeSettings;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use serde_json::json;

const HOUSEHOLD: &str = r#"
key = "household"
name = "Household"
owner = "ada"
members = ["bo"]

[[users]]
user_name = "ada"
role = "ADMIN"

[[users]]
user_name = "bo"
display_name = "Bo"
role = "BASIC"

[[accounts]]
key = "checking"
name = "Checking"
type = "checking"

[[category_groups]]
key = "fixed"
name = "Fixed"

[[category_groups.categories]]
key = "rent"
name = "Rent"

[[category_groups.categories]]
key = "utilities"
name = "Utilities"
"#;

#[tokio::test]
async fn a_declared_budget_is_listed_downloaded_and_synced_like_an_uploaded_one() {
    let app = TestApp::new().await;
    let files = [("household.toml".to_owned(), HOUSEHOLD.to_owned())];
    let declarations = Declarations::parse(&files, None, None).unwrap();
    let target = Target {
        db: &app.db,
        budgets: &app.state.budgets,
        data_dir: app.data_dir(),
    };
    let now = ScopeSettings::default().now_at(chrono::Utc::now()).unwrap();
    apply(target, &declarations, now).await.unwrap();

    // Sign-in is by user name: each first sign-in finds the declared account, and ada, the
    // first admin declared into an empty server, is its owner.
    let ada_token = app.sign_in(ada()).await;
    let bo_token = app
        .sign_in(json!({"sub": "77aa", "preferred_username": "bo"}))
        .await;
    let (ada_id, bo_id) = (app.user_id(&ada_token).await, app.user_id(&bo_token).await);
    let validated = app.get("/account/validate", Some(&ada_token)).await;
    assert_eq!(validated.json()["data"]["permission"], "ADMIN");
    // Nobody else gained an account: creation is still manual.
    let stranger = app.begin_login().await;
    let claims = json!({"sub": "99cc", "preferred_username": "cy"});
    let refused = app.finish_login(&stranger, claims).await;
    assert_ne!(refused.status, StatusCode::FOUND, "{}", refused.body);

    let id = file_id("household");
    let mut group = String::new();
    for token in [&ada_token, &bo_token] {
        let list = app.get("/sync/list-user-files", Some(token)).await;
        assert_eq!(list.status, StatusCode::OK, "{}", list.body);
        let listed = list.json()["data"].clone();
        assert_eq!(listed.as_array().unwrap().len(), 1, "{}", list.body);
        group = listed[0]["groupId"].as_str().unwrap().to_owned();
        let users = json!([
            {"userId": bo_id, "displayName": "Bo", "userName": "bo", "owner": false},
            {"userId": ada_id, "displayName": "Ada Example", "userName": "ada", "owner": true},
        ]);
        let expected = json!({
            "deleted": 0, "fileId": id, "groupId": group, "name": "Household",
            "encryptKeyId": null, "owner": ada_id, "usersWithAccess": users,
        });
        assert_eq!(listed[0], expected);
    }

    // What a member downloads opens as a budget file and holds the declared rows.
    let download = app.download(&bo_token, &id).await;
    assert_eq!(download.status, StatusCode::OK, "{}", download.text());
    let opened = Downloaded::open(&download.body).await;
    assert_eq!(opened.metadata.budget_name.as_deref(), Some("Household"));
    let accounts = account::Entity::find().all(&opened.db).await.unwrap();
    let names: Vec<Option<&str>> = accounts.iter().map(|row| row.name.as_deref()).collect();
    assert_eq!(names, [Some("Checking")]);
    let categories = category::Entity::find()
        .filter(category::Column::Tombstone.eq(0))
        .filter(category::Column::IsIncome.eq(0))
        .order_by_asc(category::Column::SortOrder)
        .all(&opened.db)
        .await
        .unwrap();
    let names: Vec<Option<&str>> = categories.iter().map(|row| row.name.as_deref()).collect();
    assert_eq!(names, [Some("Rent"), Some("Utilities")]);

    // The changes are ordinary messages: a client that has synced nothing receives every one
    // the downloaded file's own log holds.
    let logged = opened.logged().await;
    assert!(logged > 0);
    let answer = app
        .synced(&bo_token, &sync_request(&id, &group, Vec::new()))
        .await;
    assert_eq!(answer.messages.len() as u64, logged);
}
