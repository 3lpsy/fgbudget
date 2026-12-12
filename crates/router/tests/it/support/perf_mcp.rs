//! The MCP read tools over the five-year budget, each called through `/mcp` as a client calls
//! it: a tool costs its route's statements plus the key, the budget and its activity entry.

use chrono::Utc;
use serde_json::{Value, json};

use super::TestApp;
use super::api::HOME;
use super::mcp::on;
use super::measure::Report;

/// Every read the fixture's server answers. Mail is off there, as it is for its routes.
pub async fn tools(app: &mut TestApp, report: &mut Report, token: &str) {
    app.set_mcp(on());
    let key = app.key(token, false).await;
    let month = Utc::now().date_naive().format("%Y-%m").to_string();
    let home = json!({ "budget": HOME });
    let with = |field: &str, value: Value| {
        let mut arguments = home.clone();
        arguments[field] = value;
        arguments
    };
    let calls = [
        ("MCP list_budgets", "list_budgets", json!({})),
        ("MCP list_accounts", "list_accounts", home.clone()),
        ("MCP list_categories", "list_categories", home.clone()),
        ("MCP get_month", "get_month", with("month", json!(month))),
        (
            "MCP search_transactions",
            "search_transactions",
            home.clone(),
        ),
        (
            "MCP search_transactions, by text",
            "search_transactions",
            with("search", json!("payee 0042")),
        ),
        ("MCP list_payees", "list_payees", home.clone()),
        ("MCP list_rules", "list_rules", home.clone()),
        ("MCP list_recurring", "list_recurring", home.clone()),
        ("MCP list_upcoming", "list_upcoming", home.clone()),
        ("MCP list_inbox", "list_inbox", home.clone()),
        ("MCP list_proposals", "list_proposals", home.clone()),
    ];
    for (name, tool, arguments) in calls {
        report
            .time(name, None, app.mcp_done(&key, tool, arguments))
            .await;
    }
}
