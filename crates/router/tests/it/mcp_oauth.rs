//! Both credentials drive the 2026-07-28 exchange against the real router and an HTTP issuer.

use crate::support::api::household;
use crate::support::{TestApp, ada, mcp, proposals};
use axum::http::{StatusCode, header::WWW_AUTHENTICATE};
use fgbudget_config::McpOAuth;
use serde_json::{Value, json};

const RESOURCE: &str = "https://budget.example.test/mcp";
const META: &str = "/.well-known/oauth-protected-resource/mcp";
const READ: &str = "openid profile email fgbudget.read";

fn configure(app: &mut TestApp, project: Option<&str>) {
    let mut settings = mcp::on();
    settings.oauth = Some(McpOAuth {
        client_id: "resource".into(),
        client_secret_file: "fixture".into(),
        zitadel_project_id: project.map(str::to_owned),
    });
    app.set_mcp(settings);
}
fn claims(app: &TestApp) -> Value {
    json!({"active":true,"token_type":"Bearer","sub":"f3b1","iss":app.provider.issuer,"exp":chrono::Utc::now().timestamp()+300,"aud":RESOURCE,"scope":READ})
}

#[tokio::test]
async fn modern_clients_discover_and_call_using_either_header_or_oauth() {
    let mut app = TestApp::new().await;
    configure(&mut app, None);
    app.set_proposals(proposals::on());
    let session = household(&app).await;
    let key = app.key(&session, true).await;
    let oauth = "external-read";
    app.provider.set_resource_token(oauth, claims(&app), ada());
    let meta = app.get(META, None).await;
    assert_eq!(meta.status, StatusCode::OK);
    assert_eq!(meta.json()["resource"], RESOURCE);
    assert_eq!(
        meta.json()["authorization_servers"],
        json!([app.provider.issuer])
    );
    let unauthorized = app.mcp_post(None, &[], "{}").await;
    assert!(
        unauthorized.headers[WWW_AUTHENTICATE]
            .to_str()
            .unwrap()
            .contains(META)
    );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let endpoint = format!("http://{}/mcp", listener.local_addr().unwrap());
    let service = fgbudget_router::router(app.state.clone())
        .into_make_service_with_connect_info::<std::net::SocketAddr>();
    let server = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
    let http = reqwest::Client::new();
    let bearer = format!("Bearer {oauth}");
    for (hdr, credential) in [
        ("x-api-key", key.as_str()),
        ("authorization", bearer.as_str()),
    ] {
        for method in ["server/discover", "tools/list", "tools/call"] {
            let mut params = json!({"_meta":{"io.modelcontextprotocol/protocolVersion":mcp::MODERN,"io.modelcontextprotocol/clientCapabilities":{}}});
            let mut request = http
                .post(&endpoint)
                .header(hdr, credential)
                .header("mcp-method", method)
                .header("mcp-protocol-version", mcp::MODERN);
            if method == "tools/call" {
                params["name"] = json!("list_budgets");
                params["arguments"] = json!({});
                request = request.header("mcp-name", "list_budgets");
            }
            let body = json!({"jsonrpc":"2.0","id":1,"method":method,"params":params});
            let reply = request
                .header("content-type", "application/json")
                .body(body.to_string())
                .send()
                .await
                .unwrap();
            assert_eq!(reply.status(), StatusCode::OK);
            assert!(!reply.headers().contains_key("mcp-session-id"));
            let reply: Value = serde_json::from_slice(&reply.bytes().await.unwrap()).unwrap();
            let result = &reply["result"];
            match method {
                "server/discover" => assert_eq!(result["supportedVersions"][0], mcp::MODERN),
                "tools/list" => assert!(
                    !result["tools"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|t| t["name"].as_str().unwrap().starts_with("propose_"))
                ),
                _ => assert_eq!(result["isError"], false),
            }
        }
    }
    server.abort();
    let checks = app.provider.resource_checks();
    for headers in [
        vec![("x-api-key", key.as_str())],
        vec![("x-api-key", "malformed")],
    ] {
        assert_eq!(
            app.mcp_post(Some(oauth), &headers, "{}").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    for token in [&session[..], "fgb_invalid"] {
        assert_eq!(
            app.mcp_post(Some(token), &[], "{}").await.status,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(app.provider.resource_checks(), checks);
    assert_eq!(
        app.mcp_post(None, &[("x-api-key", &key), ("x-api-key", &key)], "{}")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let write = app.key(&session, false).await;
    let listed = app
        .mcp_modern_header("x-api-key", &write, "tools/list", json!({}))
        .await;
    assert!(
        listed.json()["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .any(|tool| tool["name"].as_str().unwrap().starts_with("propose_"))
    );
}

#[tokio::test]
async fn invalid_tokens_cannot_authenticate_or_provision_users() {
    let mut app = TestApp::new().await;
    configure(&mut app, None);
    household(&app).await;
    for (field, value) in [
        ("active", json!(false)),
        ("iss", json!("https://other.example")),
        ("aud", json!("browser")),
        ("exp", json!(1)),
        ("nbf", json!(u64::MAX)),
        ("token_type", json!("ID")),
        ("sub", json!("another")),
    ] {
        let mut claims = claims(&app);
        claims[field] = value;
        app.provider.set_resource_token("external", claims, ada());
        assert_eq!(
            app.mcp_post(Some("external"), &[], "{}").await.status,
            StatusCode::UNAUTHORIZED,
            "{field}"
        );
    }
    let mut c = claims(&app);
    c["scope"] = json!("openid profile email");
    app.provider.set_resource_token("external", c, ada());
    let denied = app.mcp_post(Some("external"), &[], "{}").await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert!(
        denied.headers[WWW_AUTHENTICATE]
            .to_str()
            .unwrap()
            .contains("insufficient_scope")
    );
    let mut identity = ada();
    identity["preferred_username"] = json!("new-user");
    app.provider
        .set_resource_token("external", claims(&app), identity);
    assert_eq!(
        app.mcp_post(Some("external"), &[], "{}").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert!(
        fgbudget_queries::find_user_by_name(&app.db, "new-user")
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn project_audience_and_assigned_project_role_both_gate_oauth_proposals() {
    let mut app = TestApp::new().await;
    configure(&mut app, Some("123"));
    app.set_proposals(proposals::on());
    household(&app).await;
    let mut c = claims(&app);
    c["scope"] = json!(fgbudget_oidc::resource_scopes(Some("123"), true).join(" "));
    c["aud"] = json!(["other", "123"]);
    let roles = "urn:zitadel:iam:org:project:123:roles";
    c[roles] = json!({"fgbudget.read":{"org":"example.test"}});
    c["urn:zitadel:iam:org:project:999:roles"] = json!({"fgbudget.propose":{"org":"example.test"}});
    app.provider
        .set_resource_token("external", c.clone(), ada());
    assert!(
        !app.mcp_tools("external")
            .await
            .iter()
            .any(|n| n.starts_with("propose_"))
    );
    c[roles]["fgbudget.propose"] = json!({"org":"example.test"});
    app.provider.set_resource_token("external", c, ada());
    assert!(
        app.mcp_tools("external")
            .await
            .iter()
            .any(|n| n.starts_with("propose_"))
    );
}

#[tokio::test]
async fn provider_must_advertise_s256_before_receiving_a_token() {
    let mut app = TestApp::new().await;
    app.provider.disable_pkce();
    configure(&mut app, None);
    assert_eq!(
        app.mcp_post(Some("external"), &[], "{}").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(app.provider.resource_checks(), 0);
}
