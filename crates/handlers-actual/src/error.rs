use axum::http::StatusCode;
use fgbudget_extractors::ActualError;
use fgbudget_queries::QueryError;
use fgbudget_utils::error_chain;

/// `400` with a reason: how upstream refuses most requests.
pub(crate) fn bad_request(reason: &str) -> ActualError {
    ActualError::new(StatusCode::BAD_REQUEST, reason)
}

/// `400` with a reason and upstream's sentence for it.
pub(crate) fn refused(reason: &str, details: impl Into<String>) -> ActualError {
    bad_request(reason).with_details(details)
}

/// Upstream's refusal of an actor who lacks the role or the file.
pub(crate) fn forbidden(details: &str) -> ActualError {
    ActualError::new(StatusCode::FORBIDDEN, "forbidden").with_details(details)
}

/// Upstream's answer to anything unexpected. The cause is logged here and never sent.
pub(crate) fn internal(error: &(dyn std::error::Error + 'static)) -> ActualError {
    tracing::error!(error = %error_chain(error), "request failed");
    ActualError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal-error")
}

/// A failed query whose cause the handler did not expect. A broken rule names the rule, which
/// holds no value of the request.
pub(crate) fn query_error(error: QueryError) -> ActualError {
    match error {
        QueryError::Invalid(rule) => refused("invalid-request", rule),
        other => internal(&other),
    }
}
