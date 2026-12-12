//! The assistant over the five-year budget: a turn that reads accounts, a month and the
//! newest transactions through the tool layer, a turn with no tool call, and the reads of the
//! conversation. The model is scripted, so only the server's own work is measured.

use axum::http::Method;
use serde_json::json;

use super::TestApp;
use super::assistant::{START, Scripted, calls, says, settings};
use super::measure::Report;

pub async fn assistant(app: &mut TestApp, report: &mut Report, token: &str) {
    let model = Scripted::new(vec![
        calls("list_accounts", json!({})),
        calls("list_payees", json!({ "size": 5 })),
        calls("search_transactions", json!({})),
        says("Three reads made."),
        says("No read needed."),
    ]);
    app.set_assistant(model, settings());
    let data = json!({"text": "Summarize my accounts, payees and recent transactions."});
    let name = "POST /assistant/conversations, 3 tool calls";
    let started = app.api(Method::POST, START, Some(token), Some(data));
    let started = report.time(name, None, started).await;
    assert_eq!(started.status.as_u16(), 201, "{}", started.body);
    let turn = started.json();
    let steps = turn["data"]["messages"].as_array().unwrap();
    let is_done = |step: &serde_json::Value| step["step"]["outcome"] == "done";
    assert_eq!(
        steps.iter().filter(|step| is_done(step)).count(),
        3,
        "{turn}"
    );
    let id = turn["data"]["conversation"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let path = format!("{START}/{id}/turns");
    let next = app.api_ok(Method::POST, &path, token, Some(json!({"text": "Thanks"})));
    let name = "POST /assistant/conversations/{id}/turns, no tool call";
    report.time(name, None, next).await;
    let page = app.api_get("/assistant/conversations/page", token);
    report
        .time("GET /assistant/conversations/page", None, page)
        .await;
    let path = format!("{START}/{id}");
    let one = app.api_get(&path, token);
    report
        .time("GET /assistant/conversations/{id}", None, one)
        .await;
}
