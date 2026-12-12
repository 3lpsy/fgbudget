use async_trait::async_trait;
use fgbudget_webui_apiclient::{ApiRequest, ApiResponse, Method, Transport};

/// The client's requests over real HTTP to one origin, as the browser's `fetch` sends them.
pub struct HttpTransport {
    origin: String,
    client: reqwest::Client,
}

impl HttpTransport {
    pub fn new(origin: &str) -> Self {
        Self {
            origin: origin.to_owned(),
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait(?Send)]
impl Transport for HttpTransport {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, String> {
        self.fetch(request, None).await
    }

    async fn send_pdf(&self, request: ApiRequest, bytes: Vec<u8>) -> Result<ApiResponse, String> {
        self.fetch(request, Some(bytes)).await
    }
}

impl HttpTransport {
    async fn fetch(
        &self,
        request: ApiRequest,
        pdf: Option<Vec<u8>>,
    ) -> Result<ApiResponse, String> {
        let method = match request.method {
            Method::Get => reqwest::Method::GET,
            Method::Post => reqwest::Method::POST,
            Method::Put => reqwest::Method::PUT,
            Method::Patch => reqwest::Method::PATCH,
            Method::Delete => reqwest::Method::DELETE,
        };
        let url = format!("{}{}", self.origin, request.path);
        let mut builder = self.client.request(method, url);
        if let Some(token) = &request.token {
            builder = builder.bearer_auth(token);
        }
        if let Some(bytes) = pdf {
            builder = builder
                .header("content-type", "application/pdf")
                .body(bytes);
        } else if let Some(body) = request.body {
            builder = builder
                .header("content-type", "application/json")
                .body(body);
        }
        let response = builder.send().await.map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        let body = response.text().await.map_err(|error| error.to_string())?;
        Ok(ApiResponse { status, body })
    }
}
