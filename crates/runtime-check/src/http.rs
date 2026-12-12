//! Plain GETs to the candidate: no proxy, no redirects, bounded time.
use std::time::Duration;

use reqwest::header::HeaderMap;

use crate::Outcome;

pub struct Http {
    client: reqwest::Client,
    base: String,
}

pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    headers: HeaderMap,
}

impl Reply {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }

    pub fn ensure_type(&self, route: &str, expected: &str) -> Outcome {
        match self.header("content-type") {
            Some(found) if found.starts_with(expected) => Ok(()),
            found => Err(format!("GET {route}: expected {expected}, got {found:?}")),
        }
    }
}

impl Http {
    pub fn new(base: &str) -> Outcome<Self> {
        let client = reqwest::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| format!("cannot build the HTTP client: {e}"))?;
        Ok(Self {
            client,
            base: base.to_owned(),
        })
    }

    /// The answer whatever its status.
    pub async fn get(&self, route: &str) -> Outcome<Reply> {
        self.conditional(route, None).await
    }

    pub async fn conditional(&self, route: &str, etag: Option<&str>) -> Outcome<Reply> {
        let request = self.client.get(format!("{}{route}", self.base));
        let request = if let Some(etag) = etag {
            request.header(reqwest::header::IF_NONE_MATCH, etag)
        } else {
            request
        };
        let response = request
            .send()
            .await
            .map_err(|e| format!("GET {route}: {e}"))?;
        let status = response.status().as_u16();
        let headers = response.headers().clone();
        let body = response
            .bytes()
            .await
            .map_err(|e| format!("GET {route}: {e}"))?;
        Ok(Reply {
            status,
            body: body.to_vec(),
            headers,
        })
    }

    /// The answer of a route that must succeed.
    pub async fn ok(&self, route: &str) -> Outcome<Reply> {
        let reply = self.get(route).await?;
        if reply.status == 200 {
            Ok(reply)
        } else {
            Err(format!("GET {route} answered {}", reply.status))
        }
    }
}
