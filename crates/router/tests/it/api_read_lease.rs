//! Reads of one budget beside each other through the real router: a page answers while
//! another reader holds the budget, and a change waits until every reader is done.

use std::time::Duration;

use crate::support::TestApp;
use crate::support::api::{HOME, household};
use axum::http::Method;
use fgbudget_file_store::FileId;
use serde_json::json;

#[tokio::test]
async fn a_page_answers_while_another_reader_holds_the_budget_and_a_change_waits_for_it() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let id = FileId::parse(HOME).unwrap();
    // The first read opens the budget; the reads after it find it open.
    app.api_get("/accounts", &token).await;

    // Held as a long download or report holds it.
    let reader = app.state.budgets.read(&id).await;
    let page = app.api_get("/accounts", &token);
    let page = tokio::time::timeout(Duration::from_secs(5), page).await;
    assert!(page.is_ok(), "a page waited for another reader");

    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let made = app.api(Method::POST, "/accounts", Some(&token), Some(data));
    tokio::pin!(made);
    // Driven until it waits in line behind the reader, and never past it.
    while app.state.budgets.queued(&id) < 2 {
        let early = tokio::time::timeout(Duration::from_millis(10), made.as_mut()).await;
        assert!(early.is_err(), "a change went past a reader");
    }
    drop(reader);
    let made = made.await;
    assert!(made.status.is_success(), "{}", made.body);
}
