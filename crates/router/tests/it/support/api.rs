//! Requests of fgbudget's own API as its web UI sends them: a bearer credential and the
//! `{"data": ...}` envelope both ways.

use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
use axum::http::{Method, Request, StatusCode};
use serde_json::{Value, json};

use super::{Reply, TestApp, ada};

pub const API: &str = "/api/v1";
/// The one budget most tests work in.
pub const HOME: &str = "4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e10";

impl TestApp {
    /// One request under `/api/v1`. `data` goes inside the request envelope.
    pub async fn api(
        &self,
        method: Method,
        path: &str,
        credential: Option<&str>,
        data: Option<Value>,
    ) -> Reply {
        let mut request = Request::builder()
            .method(method)
            .uri(format!("{API}{path}"));
        if let Some(credential) = credential {
            request = request.header(AUTHORIZATION, format!("Bearer {credential}"));
        }
        let body = match data {
            Some(data) => {
                request = request.header(CONTENT_TYPE, "application/json");
                Body::from(json!({ "data": data }).to_string())
            }
            None => Body::empty(),
        };
        self.send(request.body(body).unwrap()).await
    }

    /// A request that must succeed: its `data`.
    pub async fn api_ok(
        &self,
        method: Method,
        path: &str,
        credential: &str,
        data: Option<Value>,
    ) -> Value {
        let label = format!("{method} {path}");
        let reply = self.api(method, path, Some(credential), data).await;
        assert!(reply.status.is_success(), "{label}: {}", reply.body);
        let mut envelope = reply.json();
        assert!(envelope["errors"].is_null(), "{label}: {}", reply.body);
        envelope["data"].take()
    }

    pub async fn api_get(&self, path: &str, credential: &str) -> Value {
        self.api_ok(Method::GET, path, credential, None).await
    }

    /// A POST that must make something: 201 and its `data`.
    pub async fn api_made(&self, path: &str, credential: &str, data: Value) -> Value {
        let reply = self
            .api(Method::POST, path, Some(credential), Some(data))
            .await;
        assert_eq!(reply.status, StatusCode::CREATED, "{path}: {}", reply.body);
        reply.json()["data"].take()
    }

    /// A request that must be refused with this status; the code of its first error.
    pub async fn api_refused(
        &self,
        method: Method,
        path: &str,
        credential: &str,
        data: Option<Value>,
        status: StatusCode,
    ) -> String {
        let label = format!("{method} {path}");
        let reply = self.api(method, path, Some(credential), data).await;
        assert_eq!(reply.status, status, "{label}: {}", reply.body);
        let envelope = reply.json();
        assert!(envelope["data"].is_null(), "{label}: {}", reply.body);
        let errors = envelope["errors"].as_object().unwrap();
        let first = errors.values().next().unwrap();
        first[0]["code"].as_str().unwrap().to_owned()
    }

    /// An API key of a signed-in user.
    pub async fn key(&self, session: &str, read_only: bool) -> String {
        let data = json!({"name": "agent", "read_only": read_only});
        let made = self.api_made("/api-keys", session, data).await;
        made["secret"].as_str().unwrap().to_owned()
    }
}

/// Ada signed in, with one uploaded budget: her session token.
pub async fn household(app: &TestApp) -> String {
    let token = app.sign_in(ada()).await;
    app.uploaded(&token, HOME).await;
    token
}

/// The keys of a JSON object, sorted: the shape `docs/internal/API.md` promises.
pub fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// The element of a JSON array whose `field` is `wanted`.
pub fn find<'a>(list: &'a Value, field: &str, wanted: &str) -> &'a Value {
    let found = list
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item[field] == wanted);
    found.unwrap_or_else(|| panic!("nothing with {field} = {wanted} in {list}"))
}
