use crate::support::{TestApp, three_users};
use axum::http::{Method, StatusCode};
use fgbudget_config::{Overrides, SavedConfig};
use serde_json::json;

#[tokio::test]
async fn server_configuration_is_admin_session_only_and_survives_reload() {
    let mut app = TestApp::new().await;
    let directory = tempfile::tempdir().unwrap();
    let args = || Overrides {
        data_dir: Some(directory.path().to_owned()),
        ..Default::default()
    };
    let (_, config) = SavedConfig::open(args(), |_| None).unwrap();
    app.set_config(config);
    let (admin, basic, _) = three_users(&app).await;
    let key = app.key(&admin, false).await;
    let input = json!({"revision":0,"changes":{"FGBUDGET_INBOX_SURE_CONFIDENCE":"84"}});
    for credential in [None, Some(basic.as_str()), Some(key.as_str())] {
        for (method, data) in [(Method::GET, None), (Method::PATCH, Some(input.clone()))] {
            let response = app.api(method, "/server-config", credential, data).await;
            assert_eq!(
                response.status,
                if credential.is_some() {
                    StatusCode::FORBIDDEN
                } else {
                    StatusCode::UNAUTHORIZED
                },
                "{}",
                response.body
            );
        }
    }
    let changed = app
        .api_ok(Method::PATCH, "/server-config", &admin, Some(input.clone()))
        .await;
    assert_eq!(changed["revision"], 1);
    let entry = changed["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["key"] == "FGBUDGET_INBOX_SURE_CONFIDENCE")
        .unwrap();
    assert_eq!(entry["active"], "80");
    assert_eq!(entry["next"], "84");
    assert_eq!(entry["pending"], true);
    assert!(
        !app.api(Method::PATCH, "/server-config", Some(&admin), Some(input))
            .await
            .status
            .is_success()
    );
    let (config, _) = SavedConfig::open(args(), |_| None).unwrap();
    assert_eq!(config.bridge.inbox.sure_confidence, 84);
    let secret =
        json!({"revision":1,"changes":{"FGBUDGET_MAIL_AI_API_KEY_FILE":"/private/example-secret"}});
    let response = app
        .api_ok(Method::PATCH, "/server-config", &admin, Some(secret))
        .await;
    assert!(!response.to_string().contains("example-secret"));
    assert!(
        !app.api_get("/server-config", &admin)
            .await
            .to_string()
            .contains("example-secret")
    );
    for response in [response, app.api_get("/server-config", &admin).await] {
        let entry = response["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["key"] == "FGBUDGET_MAIL_AI_API_KEY_FILE")
            .unwrap();
        assert_eq!(entry["secret"], true);
        assert!(entry.get("active").is_none());
        assert!(entry.get("next").is_none());
        assert!(entry.get("saved").is_none());
        assert_eq!(entry["active_set"], false);
        assert_eq!(entry["next_set"], true);
        assert_eq!(entry["saved_set"], true);
    }
    let invalid = json!({"revision":2,"changes":{
        "FGBUDGET_MAIL_AI_API_KEY_FILE":"/private/rejected-secret",
        "FGBUDGET_INBOX_SURE_CONFIDENCE":"invalid"
    }});
    let rejected = app
        .api(Method::PATCH, "/server-config", Some(&admin), Some(invalid))
        .await;
    assert!(!rejected.status.is_success());
    assert!(!rejected.body.to_string().contains("rejected-secret"));
    let (config, reloaded) = SavedConfig::open(args(), |_| None).unwrap();
    assert_eq!(config.bridge.inbox.sure_confidence, 84);
    app.set_config(reloaded);
    let response = app.api_get("/server-config", &admin).await;
    assert!(!response.to_string().contains("example-secret"));
    let entry = response["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["key"] == "FGBUDGET_MAIL_AI_API_KEY_FILE")
        .unwrap();
    assert!(entry.get("active").is_none());
    assert!(entry.get("next").is_none());
    assert!(entry.get("saved").is_none());
    assert_eq!(entry["active_set"], true);
    assert_eq!(entry["next_set"], true);
    assert_eq!(entry["pending"], false);
}

#[tokio::test]
async fn settings_are_typed_and_a_refused_value_names_its_setting() {
    let mut app = TestApp::new().await;
    let directory = tempfile::tempdir().unwrap();
    let args = Overrides {
        data_dir: Some(directory.path().to_owned()),
        ..Default::default()
    };
    let (_, config) = SavedConfig::open(args, |_| None).unwrap();
    app.set_config(config);
    let (admin, _, _) = three_users(&app).await;
    let response = app.api_get("/server-config", &admin).await;
    let entry = |key: &str| {
        response["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["key"] == key)
            .unwrap()
            .clone()
    };
    let days = entry("FGBUDGET_RECURRING_HISTORY_DAYS");
    assert_eq!(
        (&days["kind"], &days["min"], &days["max"], &days["unit"]),
        (
            &json!("integer"),
            &json!("90"),
            &json!("3650"),
            &json!("days")
        )
    );
    assert_eq!(entry("FGBUDGET_RECURRING_ENABLED")["kind"], "switch");
    assert_eq!(entry("FGBUDGET_CONFIG")["editable"], false);
    let input = json!({"revision":0,"changes":{
        "FGBUDGET_RECURRING_HISTORY_DAYS":"365",
        "FGBUDGET_INBOX_AUTO_CONFIDENCE":"120"
    }});
    let refused = app
        .api(Method::PATCH, "/server-config", Some(&admin), Some(input))
        .await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{}", refused.body);
    let body: serde_json::Value = serde_json::from_str(&refused.body).unwrap();
    assert!(
        body["errors"]["FGBUDGET_INBOX_AUTO_CONFIDENCE"].is_array(),
        "{body}"
    );
    let unchanged = app.api_get("/server-config", &admin).await;
    assert_eq!(unchanged["revision"], 0);
}

#[tokio::test]
async fn a_server_without_saved_settings_lists_none_and_refuses_a_save() {
    let app = TestApp::new().await;
    let (admin, basic, _) = three_users(&app).await;
    let listed = app.api_get("/server-config", &admin).await;
    assert_eq!(listed, json!({"revision": 0, "entries": []}));
    let reply = app
        .api(Method::GET, "/server-config", Some(&basic), None)
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN, "{}", reply.body);
    let input = json!({"revision":0,"changes":{"FGBUDGET_INBOX_SURE_CONFIDENCE":"84"}});
    let reply = app
        .api(Method::PATCH, "/server-config", Some(&admin), Some(input))
        .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{}", reply.body);
}
