//! MCP through the real router: `POST /mcp` with an API key as a client sends it, in either
//! protocol era. Every budget, key and name here is invented.

use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Request, StatusCode};
use fgbudget_config::Mcp;
use serde_json::{Value, json};

use super::{Reply, TestApp};

pub const MCP: &str = "/mcp";
pub const MODERN: &str = "2026-07-28";

/// The endpoint on, proposals allowed, and a limit no test reaches by accident.
pub fn on() -> Mcp {
    Mcp {
        oauth: None,
        consent: None,
        enabled: true,
        allow_proposals: true,
        allow_writes: false,
        calls_per_minute: 6000,
    }
}

impl TestApp {
    /// The same server with these MCP settings in place of the default, which is off.
    pub fn set_mcp(&mut self, settings: Mcp) {
        self.state = self.state.clone().with_mcp(settings);
        self.router = super::router(&self.state);
    }

    pub fn enable_consent(&mut self) {
        self.enable_consent_with(true);
    }

    /// Budget-hosted consent on, with direct MCP writes on or off.
    pub fn enable_consent_with(&mut self, allow_writes: bool) {
        self.enable_consent_switches(allow_writes, true);
    }

    /// Budget-hosted consent on, with direct MCP writes and MCP proposals each on or off.
    pub fn enable_consent_switches(&mut self, allow_writes: bool, allow_proposals: bool) {
        use super::provider::{CONSENT_CLIENT, CONSENT_REDIRECT, CONSENT_SECRET};
        use fgbudget_config::{McpConsent, McpOAuth};
        use fgbudget_oidc::{OidcClient, OidcSettings};
        let mut settings = on();
        settings.allow_writes = allow_writes;
        settings.allow_proposals = allow_proposals;
        settings.oauth = Some(McpOAuth {
            client_id: "resource".into(),
            client_secret_file: "fixture".into(),
            zitadel_project_id: None,
        });
        settings.consent = Some(McpConsent {
            cli_id: "budget-cli".into(),
            https_clients: [(
                "remote-cli".to_owned(),
                "https://client.example/callback".to_owned(),
            )]
            .into(),
            upstream_id: CONSENT_CLIENT.into(),
            upstream_secret_file: "fixture".into(),
        });
        let upstream = OidcClient::new(OidcSettings {
            issuer: &self.provider.issuer,
            client_id: CONSENT_CLIENT,
            client_secret: CONSENT_SECRET,
            redirect_uri: CONSENT_REDIRECT,
            ca_file: None,
            timeouts: Default::default(),
        })
        .unwrap()
        .with_introspection("resource", "resource-secret")
        .unwrap();
        self.state = self
            .state
            .clone()
            .with_mcp(settings)
            .with_consent(Some(fgbudget_mcp_grants::ConsentServer::new(upstream)));
        self.router = super::router(&self.state);
    }

    /// One POST to `/mcp`: the key as a bearer credential, these headers and this body.
    pub async fn mcp_post(&self, key: Option<&str>, headers: &[(&str, &str)], body: &str) -> Reply {
        let mut request = Request::post(MCP).header(CONTENT_TYPE, "application/json");
        if let Some(key) = key {
            request = request.header(AUTHORIZATION, format!("Bearer {key}"));
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        self.send(request.body(Body::from(body.to_owned())).unwrap())
            .await
    }

    /// A modern request: `_meta` names the version and the headers repeat what routes it.
    pub async fn mcp_modern(&self, key: &str, method: &str, params: Value) -> Reply {
        self.mcp_modern_header("authorization", &format!("Bearer {key}"), method, params)
            .await
    }

    pub async fn mcp_modern_header(
        &self,
        header: &str,
        value: &str,
        method: &str,
        params: Value,
    ) -> Reply {
        let mut params = params;
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": MODERN,
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let name = params["name"].as_str().unwrap_or_default().to_owned();
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let mut headers = vec![
            (header, value),
            ("mcp-protocol-version", MODERN),
            ("mcp-method", method),
        ];
        if method == "tools/call" {
            headers.push(("mcp-name", name.as_str()));
        }
        self.mcp_post(None, &headers, &body.to_string()).await
    }

    /// A legacy request at `2025-11-25`, as a client sends one after `initialize`.
    pub async fn mcp_legacy(&self, key: &str, method: &str, params: Value) -> Reply {
        let body = json!({"jsonrpc": "2.0", "id": "l1", "method": method, "params": params});
        let headers = [("mcp-protocol-version", "2025-11-25")];
        self.mcp_post(Some(key), &headers, &body.to_string()).await
    }

    /// A modern `tools/call` answered 200 with a result: the result.
    pub async fn mcp_call(&self, key: &str, tool: &str, arguments: Value) -> Value {
        let params = json!({"name": tool, "arguments": arguments});
        let reply = self.mcp_modern(key, "tools/call", params).await;
        assert_eq!(reply.status, StatusCode::OK, "{tool}: {}", reply.body);
        let mut body = reply.json();
        assert!(body["error"].is_null(), "{tool}: {}", reply.body);
        body["result"].take()
    }

    /// A call that must answer: its structured content.
    pub async fn mcp_done(&self, key: &str, tool: &str, arguments: Value) -> Value {
        let mut result = self.mcp_call(key, tool, arguments).await;
        assert_eq!(result["isError"], false, "{tool}: {result}");
        result["structuredContent"].take()
    }

    /// A call that must be refused as a result: the refusal's code.
    pub async fn mcp_refused(&self, key: &str, tool: &str, arguments: Value) -> String {
        let result = self.mcp_call(key, tool, arguments).await;
        assert_eq!(result["isError"], true, "{tool}: {result}");
        let code = result["structuredContent"]["error"]["code"].as_str();
        code.unwrap_or_else(|| panic!("{tool}: no code in {result}"))
            .to_owned()
    }

    /// The names `tools/list` gives this key, in order.
    pub async fn mcp_tools(&self, key: &str) -> Vec<String> {
        let reply = self.mcp_modern(key, "tools/list", json!({})).await;
        assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
        let tools = reply.json()["result"]["tools"].take();
        let names = tools.as_array().unwrap().iter();
        names
            .map(|tool| tool["name"].as_str().unwrap().to_owned())
            .collect()
    }
}

/// The house's code of a refusal sent before the message was read.
pub fn refusal_code(reply: &Reply) -> String {
    let body = reply.json();
    assert!(body.get("id").is_none(), "no id: {}", reply.body);
    assert_eq!(body["error"]["code"], -32001, "{}", reply.body);
    body["error"]["data"]["code"].as_str().unwrap().to_owned()
}
