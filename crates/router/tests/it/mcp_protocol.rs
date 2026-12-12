//! The MCP endpoint as a client meets it: both protocol eras, the headers a modern request
//! repeats, the refusals before a message is read, the switch and the limit. Everyone is
//! invented.

use crate::support;
use crate::support::api::household;
use crate::support::mcp::{MCP, MODERN, on, refusal_code};
use crate::support::{PUBLIC_URL, TestApp};
use axum::body::Body;
use axum::http::header::{ALLOW, AUTHORIZATION, CONTENT_TYPE, COOKIE, WWW_AUTHENTICATE};
use axum::http::{Method, Request, StatusCode};
use fgbudget_config::Mcp;
use serde_json::{Value, json};

async fn started() -> (TestApp, String, String) {
    let mut app = TestApp::new().await;
    app.set_mcp(on());
    let token = household(&app).await;
    let key = app.key(&token, false).await;
    (app, token, key)
}

fn ping() -> String {
    json!({"jsonrpc": "2.0", "id": 9, "method": "ping"}).to_string()
}

#[tokio::test]
async fn mcp_protocol_modern_discovers_lists_and_calls_with_complete_results() {
    let (app, _, key) = started().await;
    let reply = app.mcp_modern(&key, "server/discover", json!({})).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let found = reply.json()["result"].take();
    assert_eq!(found["resultType"], "complete");
    assert_eq!(found["supportedVersions"][0], MODERN);
    assert_eq!(found["capabilities"]["tools"]["listChanged"], false);
    assert_eq!(
        (found["ttlMs"].as_u64(), found["cacheScope"].as_str()),
        (Some(300_000), Some("public"))
    );
    let server = &found["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert_eq!(server["name"], "fgbudget");
    assert_eq!(server["version"], support::TEST_SERVER_VERSION);
    assert!(
        found["instructions"]
            .as_str()
            .unwrap()
            .contains("list_budgets")
    );

    let reply = app.mcp_modern(&key, "tools/list", json!({})).await;
    let listed = reply.json()["result"].take();
    assert_eq!(
        (listed["resultType"].as_str(), listed["cacheScope"].as_str()),
        (Some("complete"), Some("private"))
    );
    let tools = listed["tools"].as_array().unwrap();
    assert_eq!(tools[0]["name"], "list_budgets");
    let accounts = tools
        .iter()
        .find(|tool| tool["name"] == "list_accounts")
        .unwrap();
    assert_eq!(accounts["annotations"]["readOnlyHint"], true);
    assert_eq!(accounts["annotations"]["destructiveHint"], false);
    assert_eq!(accounts["inputSchema"]["additionalProperties"], false);
    assert_eq!(
        accounts["outputSchema"]["oneOf"][0]["properties"]["accounts"]["type"],
        "array"
    );

    let result = app.mcp_call(&key, "list_budgets", json!({})).await;
    assert_eq!(result["resultType"], "complete");
    let budgets = &result["structuredContent"]["budgets"];
    assert_eq!(budgets.as_array().unwrap().len(), 1, "{result}");
    let text = result["content"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        result["structuredContent"]
    );
}

#[tokio::test]
async fn mcp_protocol_legacy_initializes_pings_and_takes_notifications() {
    let (app, _, key) = started().await;
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": {"name": "invented-client", "version": "1"}}});
    let reply = app.mcp_post(Some(&key), &[], &init.to_string()).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let result = reply.json()["result"].take();
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["serverInfo"]["name"], "fgbudget");
    assert_eq!(
        result["serverInfo"]["version"],
        support::TEST_SERVER_VERSION
    );
    assert!(result.get("resultType").is_none(), "{result}");

    let note = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let taken = app.mcp_post(Some(&key), &[], &note.to_string()).await;
    assert_eq!(
        (taken.status, taken.body.as_str()),
        (StatusCode::ACCEPTED, "")
    );
    let pong = app.mcp_post(Some(&key), &[], &ping()).await;
    assert_eq!(
        pong.json(),
        json!({"jsonrpc": "2.0", "id": 9, "result": {}})
    );

    let listed = app.mcp_legacy(&key, "tools/list", json!({})).await;
    let listed = listed.json()["result"].take();
    assert!(
        listed.get("ttlMs").is_none() && listed["tools"].is_array(),
        "{listed}"
    );
    let called = app
        .mcp_legacy(
            &key,
            "tools/call",
            json!({"name": "list_accounts", "arguments": {}}),
        )
        .await;
    let called = called.json()["result"].take();
    assert_eq!(called["isError"], false, "{called}");
    assert!(
        called["structuredContent"]["accounts"].is_array(),
        "{called}"
    );
    let unknown = app.mcp_legacy(&key, "resources/list", json!({})).await;
    assert_eq!(unknown.status, StatusCode::OK);
    assert_eq!(unknown.json()["error"]["code"], -32601);
}

#[tokio::test]
async fn mcp_protocol_refuses_what_does_not_agree_with_itself() {
    let (app, _, key) = started().await;
    let body = |method: &str| {
        json!({"jsonrpc": "2.0", "id": 2, "method": method, "params": {"_meta": {
            "io.modelcontextprotocol/protocolVersion": MODERN,
            "io.modelcontextprotocol/clientCapabilities": {}}}})
        .to_string()
    };
    let headers = [("mcp-protocol-version", MODERN)];
    let missing = app
        .mcp_post(Some(&key), &headers, &body("tools/list"))
        .await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST, "{}", missing.body);
    assert_eq!(missing.json()["error"]["code"], -32020);
    let unknown = app.mcp_modern(&key, "resources/list", json!({})).await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.json()["error"]["code"], -32601);
    let batch = format!("[{}]", ping());
    let batch = app.mcp_post(Some(&key), &[], &batch).await;
    assert_eq!(
        (batch.status, batch.json()["error"]["code"].as_i64()),
        (StatusCode::BAD_REQUEST, Some(-32600))
    );
    let future = [("mcp-protocol-version", "2099-01-01")];
    let future = app.mcp_post(Some(&key), &future, &ping()).await;
    assert_eq!(future.status, StatusCode::BAD_REQUEST);
    assert_eq!(future.json()["error"]["data"]["requested"], "2099-01-01");
    let nameless = app
        .mcp_modern(&key, "tools/call", json!({"name": "no_such_tool"}))
        .await;
    assert_eq!(
        nameless.json()["error"]["code"],
        -32602,
        "{}",
        nameless.body
    );

    let text = Request::post(MCP)
        .header(AUTHORIZATION, format!("Bearer {key}"))
        .header(CONTENT_TYPE, "text/plain")
        .body(Body::from(ping()))
        .unwrap();
    let text = app.send(text).await;
    assert_eq!(
        text.status,
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        "{}",
        text.body
    );
    let get = Request::get(MCP).header(AUTHORIZATION, format!("Bearer {key}"));
    let get = app.send(get.body(Body::empty()).unwrap()).await;
    assert_eq!(get.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(get.headers[ALLOW], "POST");
}

#[tokio::test]
async fn mcp_protocol_admits_only_a_bearer_key_from_no_foreign_page() {
    let (app, token, key) = started().await;
    let refused = app.mcp_post(None, &[], &ping()).await;
    assert_eq!(refused.status, StatusCode::UNAUTHORIZED);
    assert_eq!(refused.headers[WWW_AUTHENTICATE], "Bearer");
    assert_eq!(refusal_code(&refused), "unauthenticated");
    // A session is no MCP credential, however it is sent.
    let as_bearer = app.mcp_post(Some(&token), &[], &ping()).await;
    assert_eq!(
        as_bearer.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        as_bearer.body
    );
    let cookie = format!("fgbudget_session={token}");
    for (name, value) in [
        ("x-actual-token", key.as_str()),
        (COOKIE.as_str(), cookie.as_str()),
    ] {
        let reply = app.mcp_post(None, &[(name, value)], &ping()).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{name}");
    }
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": "ping", "token": key}).to_string();
    assert_eq!(
        app.mcp_post(None, &[], &body).await.status,
        StatusCode::UNAUTHORIZED
    );
    let foreign = [("origin", "https://elsewhere.example.test")];
    let foreign = app.mcp_post(Some(&key), &foreign, &ping()).await;
    assert_eq!(foreign.status, StatusCode::FORBIDDEN);
    assert_eq!(refusal_code(&foreign), "unauthorized");
    let own = app
        .mcp_post(Some(&key), &[("origin", PUBLIC_URL)], &ping())
        .await;
    assert_eq!(own.status, StatusCode::OK, "{}", own.body);
    // A read-only key reads.
    let reader = app.key(&token, true).await;
    assert_eq!(
        app.mcp_post(Some(&reader), &[], &ping()).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn mcp_protocol_off_answers_409_and_about_says_so() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let key = app.key(&token, false).await;
    let off = app.mcp_post(Some(&key), &[], &ping()).await;
    assert_eq!(off.status, StatusCode::CONFLICT, "{}", off.body);
    assert_eq!(refusal_code(&off), "feature-disabled");
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(about.json()["data"]["features"]["mcp"], false);
    app.set_mcp(on());
    let about = app.api(Method::GET, "/about", None, None).await;
    assert_eq!(about.json()["data"]["features"]["mcp"], true);
    assert_eq!(
        app.mcp_post(Some(&key), &[], &ping()).await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn mcp_protocol_counts_calls_per_key() {
    let mut app = TestApp::new().await;
    app.set_mcp(Mcp {
        calls_per_minute: 2,
        ..on()
    });
    let token = household(&app).await;
    let (first, second) = (app.key(&token, false).await, app.key(&token, true).await);
    for _ in 0..2 {
        assert_eq!(
            app.mcp_post(Some(&first), &[], &ping()).await.status,
            StatusCode::OK
        );
    }
    let limited = app.mcp_post(Some(&first), &[], &ping()).await;
    assert_eq!(limited.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(refusal_code(&limited), "rate_limited");
    assert_eq!(
        app.mcp_post(Some(&second), &[], &ping()).await.status,
        StatusCode::OK
    );
}
