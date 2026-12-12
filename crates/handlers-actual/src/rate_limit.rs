use std::net::IpAddr;

use axum::http::StatusCode;
use chrono::Utc;
use fgbudget_auth::FailureLimiter;
use fgbudget_extractors::ActualError;

/// Runs a public sign-in step under upstream's limit: an address past its failures is answered
/// `too-many-requests` without the step running, and every refusal counts as one more.
pub(crate) async fn limited<T>(
    limiter: &FailureLimiter,
    client: IpAddr,
    step: impl Future<Output = Result<T, ActualError>>,
) -> Result<T, ActualError> {
    if limiter.is_limited(client, Utc::now().timestamp()) {
        let status = StatusCode::TOO_MANY_REQUESTS;
        return Err(ActualError::new(status, "too-many-requests"));
    }
    let result = step.await;
    if result.is_err() {
        limiter.record(client, Utc::now().timestamp());
    }
    result
}
