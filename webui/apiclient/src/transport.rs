use async_trait::async_trait;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// One call. Not `Debug`: it can carry a token.
pub struct ApiRequest {
    pub method: Method,
    pub is_long: bool,
    /// The path from the origin, with its query.
    pub path: String,
    /// A credential to name as `Authorization: Bearer`. A browser's calls have none but the
    /// one that trades a token for the session cookie, which then rides along by itself.
    pub token: Option<String>,
    /// JSON, already in the request envelope.
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiResponse {
    pub status: u16,
    pub body: String,
}

/// Carries one request to whatever answers it: the browser's `fetch`, or a test's canned reply.
/// `Err` is why no answer arrived.
#[async_trait(?Send)]
pub trait Transport {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, String>;

    async fn send_pdf(&self, _request: ApiRequest, _bytes: Vec<u8>) -> Result<ApiResponse, String> {
        Err("PDF transport unavailable".to_owned())
    }

    async fn assistant_stream(
        &self,
        request: ApiRequest,
        _update: std::rc::Rc<dyn Fn(fgbudget_webui_model::TurnUpdate)>,
    ) -> Result<ApiResponse, String> {
        self.send(request).await
    }
}
