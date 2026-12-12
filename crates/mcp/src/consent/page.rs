use axum::http::header;
use axum::response::{IntoResponse, Response};

use super::common::secure;

pub async fn stylesheet() -> Response {
    secure(
        (
            [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
            include_str!("page.css"),
        )
            .into_response(),
    )
}

/// The access choices beyond Read Only that this person may take on this server. The
/// decision handler checks the same rules again: the page only leaves out what would fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub propose: bool,
    pub write: bool,
}

/// One stacked choice: the radio, its name, and one line under it saying what it allows.
fn choice(value: &str, name: &str, line: &str, is_checked: bool) -> String {
    let checked = if is_checked { " checked" } else { "" };
    format!(
        r#"<label><input type="radio" name="access" value="{value}"{checked}><span>{name}</span><span class="say">{line}</span></label>"#
    )
}

pub fn render(choices: Choices, csrf: &str, client: &str) -> String {
    // The handle is generated server-side and the client name is a registered one; render no other request field.
    let mut offered = choice("read", "Read Only", "Reads budgets.", true);
    if choices.propose {
        let line = "Suggests changes. Each waits for your approval.";
        offered.push_str(&choice("propose", "Read + Propose", line, false));
    }
    if choices.write {
        let line = "Creates, edits and deletes budget records.";
        offered.push_str(&choice("budget_write", "Read + Write", line, false));
    }
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Authorize {client}</title><link rel="stylesheet" href="/mcp/oauth/consent.css"></head>
<body><header>Budget</header><main><h1>Authorize {client}</h1>
<p>Choose how this client can access the budgets you can open.</p>
<form method="post" action="/mcp/oauth/consent"><input type="hidden" name="csrf" value="{csrf}">
<fieldset><legend>Access</legend><div class="choices">{offered}</div></fieldset>
<div class="expiration"><label for="days">Access expires in</label>
<select id="days" name="days"><option value="1" selected>1 day</option><option value="7">7 days</option>
<option value="30">30 days</option><option value="90">90 days</option></select></div>
<div class="actions"><button class="primary" type="submit" name="decision" value="authorize">Authorize</button>
<button type="submit" name="decision" value="deny">Cancel</button></div></form></main></body></html>"#
    )
}
