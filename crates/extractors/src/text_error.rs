use std::borrow::Cow;

use axum::http::StatusCode;
use axum::http::header::CONTENT_TYPE;
use axum::response::{IntoResponse, Response};

/// What Express labels a string body. Clients read the text and ignore the type.
const EXPRESS_TEXT: &str = "text/html; charset=utf-8";

/// A failed request as upstream's sync and file routes word most of theirs: a bare string,
/// which the client takes as the reason. The text is one of the server's own, never input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextError {
    pub status: StatusCode,
    pub text: Cow<'static, str>,
}

impl TextError {
    pub fn new(status: StatusCode, text: impl Into<Cow<'static, str>>) -> Self {
        Self {
            status,
            text: text.into(),
        }
    }

    /// `400`, the status of nearly every refusal of these routes.
    pub fn bad_request(text: impl Into<Cow<'static, str>>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, text)
    }
}

impl IntoResponse for TextError {
    fn into_response(self) -> Response {
        let content_type = [(CONTENT_TYPE, EXPRESS_TEXT)];
        (self.status, content_type, self.text.into_owned()).into_response()
    }
}
