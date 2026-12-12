use fgbudget_wire_meta::ApiError;

/// A path under the API prefix that no route answers: the API's own 404, not the web UI's page.
pub(crate) async fn api_not_found() -> ApiError {
    ApiError::not_found("No such endpoint")
}
