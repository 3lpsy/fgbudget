//! What a failed call reports to monitoring.
use crate::{ApiResponse, Failure, Method};

fn answer(status: u16, body: &str) -> Result<ApiResponse, String> {
    Ok(ApiResponse {
        status,
        body: body.to_owned(),
    })
}

#[test]
fn a_success_or_a_session_refusal_reports_nothing() {
    assert_eq!(
        Failure::of(Method::Get, "/api/v1/months/2026-01", &answer(200, "{}")),
        None
    );
    assert_eq!(
        Failure::of(Method::Delete, "/api/v1/payees/p", &answer(204, "")),
        None
    );
}

#[test]
fn a_refusal_reports_the_status_the_servers_error_and_the_full_url() {
    let body =
        r#"{"errors":{"request":[{"code":"locked","message":"The budget is being rewritten"}]}}"#;
    let url = "/api/v1/accounts/3f2b8c1e-9d4a-4f6b-8e2a-1c5d7e9f0a1b/close?budget=b1";
    let failure = Failure::of(Method::Post, url, &answer(409, body)).expect("a failure");
    assert_eq!(
        failure,
        Failure {
            error_kind: "server",
            message: "HTTP 409: The budget is being rewritten".to_owned(),
            http_method: "POST",
            http_status: Some(409),
            url: url.to_owned(),
            server_error_code: Some("locked".to_owned()),
            server_error: Some(body.to_owned()),
        }
    );
}

#[test]
fn a_body_without_the_envelope_is_kept_and_cut() {
    let body = "é".repeat(3000);
    let failure =
        Failure::of(Method::Get, "/api/v1/about", &answer(502, &body)).expect("a failure");
    assert_eq!(failure.message, "HTTP 502");
    assert_eq!(failure.server_error_code, None);
    let kept = failure.server_error.expect("the body");
    assert_eq!(kept.chars().count(), 2048);
    assert!(body.starts_with(&kept));
}

#[test]
fn no_answer_reports_the_transport_reason() {
    let failure = Failure::of(
        Method::Put,
        "/api/v1/months/2026-01/hold",
        &Err("TypeError: Failed to fetch".to_owned()),
    )
    .expect("a failure");
    assert_eq!(failure.error_kind, "transport");
    assert_eq!(failure.message, "TypeError: Failed to fetch");
    assert_eq!(failure.http_status, None);
    assert_eq!(failure.http_method, "PUT");
}

#[test]
fn a_registered_reporter_sees_each_failure_once() {
    thread_local! {
        static SEEN: std::cell::RefCell<Vec<Failure>> = const { std::cell::RefCell::new(Vec::new()) };
    }
    crate::on_failure(|failure| SEEN.with(|seen| seen.borrow_mut().push(failure.clone())));
    let _ = crate::observe(Method::Get, "/api/v1/about", answer(200, "{}"));
    let _ = crate::observe(Method::Get, "/api/v1/about", answer(500, "{}"));
    assert_eq!(SEEN.with(|seen| seen.borrow().len()), 1);
}
