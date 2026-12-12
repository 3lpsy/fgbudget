use async_trait::async_trait;
use gloo_net::http::{Method as HttpMethod, RequestBuilder};
use web_sys::RequestCredentials;

use crate::{ApiRequest, ApiResponse, Method, Transport, observe};

/// The header the server asks of every write that rides on the session cookie. A page of
/// another origin cannot add it, so it cannot spend the cookie.
const OWN_REQUEST: (&str, &str) = ("x-fgbudget-request", "1");

/// HTTP through the browser's `fetch`, to the origin the page came from, with its cookies.
#[derive(Default)]
pub struct FetchTransport;

#[async_trait(?Send)]
impl Transport for FetchTransport {
    async fn assistant_stream(
        &self,
        request: ApiRequest,
        update: std::rc::Rc<dyn Fn(fgbudget_webui_model::TurnUpdate)>,
    ) -> Result<ApiResponse, String> {
        let (method, url) = (request.method, request.path.clone());
        observe(method, &url, super::stream::read(request, update).await)
    }

    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, String> {
        let (method, url) = (request.method, request.path.clone());
        observe(method, &url, fetch(request, None).await)
    }
    async fn send_pdf(&self, request: ApiRequest, bytes: Vec<u8>) -> Result<ApiResponse, String> {
        let (method, url) = (request.method, request.path.clone());
        observe(method, &url, fetch(request, Some(bytes)).await)
    }
}

async fn fetch(request: ApiRequest, pdf: Option<Vec<u8>>) -> Result<ApiResponse, String> {
    let method = match request.method {
        Method::Get => HttpMethod::GET,
        Method::Post => HttpMethod::POST,
        Method::Put => HttpMethod::PUT,
        Method::Patch => HttpMethod::PATCH,
        Method::Delete => HttpMethod::DELETE,
    };
    let deadline = super::deadline::Deadline::new(request.is_long)?;
    let mut builder = RequestBuilder::new(&request.path)
        .method(method)
        .abort_signal(Some(&deadline.signal()))
        .credentials(RequestCredentials::SameOrigin)
        .header(OWN_REQUEST.0, OWN_REQUEST.1);
    if let Some(token) = &request.token {
        builder = builder.header("authorization", &format!("Bearer {token}"));
    }
    let request = match (pdf, request.body) {
        (Some(bytes), _) => builder
            .header("content-type", "application/pdf")
            .body(js_sys::Uint8Array::from(bytes.as_slice())),
        (None, Some(body)) => builder
            .header("content-type", "application/json")
            .body(body),
        (None, None) => builder.build(),
    }
    .map_err(|error| error.to_string())?;
    let response = request.send().await.map_err(|error| error.to_string())?;
    let status = response.status();
    let body = response.text().await.map_err(|error| error.to_string())?;
    Ok(ApiResponse { status, body })
}
