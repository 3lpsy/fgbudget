//! Recurring items through the real router: a server with them on, and charges that make a
//! monthly series in a fresh budget. Every payee and amount is invented.

use axum::http::Method;
use chrono::{Datelike, Months, NaiveDate, Utc};
use fgbudget_handlers::RecurringSettings;
use serde_json::{Value, json};

use super::TestApp;
use super::api::household;
use super::proposals::{account, id};

pub const SUMMARY: &str = "/recurring/summary";
pub const ITEMS: &str = "/recurring/items";
pub const ITEMS_PAGE: &str = "/recurring/items/page";
pub const SUGGESTIONS_PAGE: &str = "/recurring/suggestions/page";
pub const DECIDE: &str = "/recurring/suggestions/decide";
pub const UNDO: &str = "/recurring/suggestions/undo";
pub const SCAN: &str = "/recurring/scan";
pub const UPCOMING: &str = "/recurring/upcoming";
/// Shaped like a schedule's id and nobody's.
pub const NO_ITEM: &str = "5b2e8c1d-3f4a-4b6c-9d7e-1a2b3c4d5e6f";

/// The default settings with the feature on.
pub fn on() -> RecurringSettings {
    RecurringSettings {
        enabled: true,
        ..RecurringSettings::default()
    }
}

/// A server with recurring items on and ada signed in to her one budget, which holds one
/// account: the server, her token and the account's id.
pub async fn started() -> (TestApp, String, String) {
    let mut app = TestApp::new().await;
    app.set_recurring(on());
    let token = household(&app).await;
    let checking = account(&app, &token, "Invented Checking").await;
    (app, token, checking)
}

pub fn item(id: &str) -> String {
    format!("{ITEMS}/{id}")
}

pub fn charges(id: &str) -> String {
    format!("{ITEMS}/{id}/charges/page")
}

/// The day a monthly series falls on, `back` months before this one: never past the 28th,
/// so every month has it, and never after today.
pub fn monthly_day(back: u32) -> NaiveDate {
    let today = Utc::now().date_naive();
    let this_month = today.with_day(today.day().min(28)).unwrap();
    this_month.checked_sub_months(Months::new(back)).unwrap()
}

/// A charge on `date`, cleared, without a category.
pub fn charge(account: &str, payee: &str, amount: i64, date: NaiveDate) -> Value {
    json!({
        "date": date.to_string(), "account_id": account, "payee_name": payee,
        "category_id": null, "amount": amount, "notes": "", "cleared": true,
        "transfer_account_id": null, "splits": [],
    })
}

/// `months` charges of one amount at one payee, one a month up to this one: the ids, oldest
/// first.
pub async fn series(
    app: &TestApp,
    token: &str,
    (account, payee): (&str, &str),
    amount: i64,
    months: u32,
) -> Vec<String> {
    let mut ids = Vec::new();
    for back in (0..months).rev() {
        let data = charge(account, payee, amount, monthly_day(back));
        ids.push(id(&app.api_made("/transactions", token, data).await));
    }
    ids
}

/// Runs one pass now: what it found.
pub async fn scan(app: &TestApp, token: &str) -> Value {
    app.api_ok(Method::POST, SCAN, token, None).await
}

pub async fn suggestions(app: &TestApp, token: &str) -> Vec<Value> {
    let page = app.api_get(SUGGESTIONS_PAGE, token).await;
    page["items"].as_array().unwrap().clone()
}

pub async fn items(app: &TestApp, token: &str) -> Vec<Value> {
    let page = app.api_get(ITEMS_PAGE, token).await;
    page["items"].as_array().unwrap().clone()
}

pub fn decide(ids: &[&str], action: &str) -> Value {
    json!({"ids": ids, "action": action})
}

/// The schedule a transaction is linked to, as the transaction list shows it.
pub async fn linked(app: &TestApp, token: &str, transaction: &str) -> Value {
    let row = super::proposals::row(app, token, transaction).await;
    row.get("recurring_id").cloned().unwrap_or(Value::Null)
}
