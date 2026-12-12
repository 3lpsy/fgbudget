use std::io::Write;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode};
use fgbudget_config::{Config, Overrides};
use fgbudget_handlers::{AppState, SignInSettings};
use fgbudget_handlers_proposals::Filing;
use fgbudget_server::{mint_dev_key, mint_dev_session};
use tower::ServiceExt;

/// The settings of a server whose config file holds `lines`, with `data` as its directory.
fn config(data: &std::path::Path, lines: &str) -> Config {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(lines.as_bytes()).unwrap();
    let args = Overrides {
        config: Some(file.path().to_owned()),
        data_dir: Some(data.to_owned()),
        ..Overrides::default()
    };
    fgbudget_config::load(args, |_| None).unwrap()
}

#[tokio::test]
async fn dev_key_is_refused_unless_the_config_file_says_development() {
    let data = tempfile::tempdir().unwrap();
    let refused = mint_dev_key(&config(data.path(), ""), "ada", false).await;
    assert!(refused.unwrap_err().to_string().contains("dev_mode = true"));
    // Refused before anything was created.
    assert!(!data.path().join("server.db").exists());
}

#[tokio::test]
async fn a_dev_key_signs_its_user_in_and_the_first_user_is_the_owner() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path(), "dev_mode = true\n");
    let ada = mint_dev_key(&config, "ada", false).await.unwrap();
    let bo = mint_dev_key(&config, "bo", true).await.unwrap();
    assert!(ada.starts_with("fgb_") && bo.starts_with("fgb_") && ada != bo);

    let db = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let state = AppState::new(
        env!("CARGO_PKG_VERSION"),
        "26.10.0",
        db,
        data.path(),
        SignInSettings::default(),
        Arc::new(Filing),
    );
    let peer = SocketAddr::from(([127, 0, 0, 1], 40000));
    let app = fgbudget_server::app(state, None).layer(MockConnectInfo(peer));
    for (key, name, permission) in [(&ada, "ada", "ADMIN"), (&bo, "bo", "BASIC")] {
        let request = Request::get("/account/validate").header("x-actual-token", key);
        let response = app
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{name}");
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        assert!(body.contains(&format!(r#""userName":"{name}""#)), "{body}");
        assert!(body.contains(permission), "{name}: {body}");
    }
}

#[tokio::test]
async fn dev_key_mints_while_a_server_holds_the_data_directory() {
    let data = tempfile::tempdir().unwrap();
    let config = config(data.path(), "dev_mode = true\n");
    // What `serve` holds for as long as it runs, with its database open beside it.
    let held = fgbudget_server::lock_data_dir(data.path()).unwrap();
    let serving = fgbudget_migrations::connect(&data.path().join("server.db"))
        .await
        .unwrap();
    let key = mint_dev_key(&config, "ada", false).await.unwrap();
    let session = mint_dev_session(&config, "ada").await.unwrap();
    assert!(key.starts_with("fgb_") && !session.is_empty());
    // The server's own connection sees the user the mint created.
    let users = fgbudget_queries::count_users(&serving).await.unwrap();
    assert_eq!(users, 1);
    // A second writer of budget files is still refused.
    assert!(fgbudget_server::lock_data_dir(data.path()).is_err());
    drop(held);
}
