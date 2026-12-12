use crate::support::TestApp;
use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;

#[tokio::test]
async fn info_answers_the_build_an_actual_client_reads() {
    let app = TestApp::new().await;
    let reply = app.get("/info", None).await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.headers[CONTENT_TYPE], "application/json");
    assert!(reply.headers.contains_key("x-request-id"));
    // Frozen: the key names and their order are upstream's.
    assert_eq!(
        reply.body,
        r#"{"build":{"name":"@actual-app/sync-server","description":"actual syncing server","version":"26.10.0"}}"#
    );
}
