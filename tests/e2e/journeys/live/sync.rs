//! What the screen shows against what a fresh GET answers. Each check polls until the two
//! agree: the page refetches after a write on its own time, and a figure that never catches
//! up is the bug these journeys exist to find.
use std::time::{Duration, Instant};

use fgbudget_e2e::{App, Outcome, Reader};
use serde_json::{Value, json};

const LIMIT: Duration = Duration::from_secs(20);

/// Money as the screen writes it, in minor units: `$1,234.50`, `−84.50`, `+12.00`, `950`.
const MONEY: &str = "const money = t => { if (t == null) return null; const s = t.replace(/^[A-Za-z ]+/, '').replace(/[$,+\\s]/g, '').replace('\\u2212', '-'); if (!/^-?\\d+(\\.\\d\\d)?$/.test(s)) return 'not money: ' + t; const [w, c = '00'] = s.replace('-', '').split('.'); return (s.startsWith('-') ? -1 : 1) * (Number(w) * 100 + Number(c)); }; const text = (e, s) => e.querySelector(s)?.textContent.trim() ?? null;";

/// Evaluates `shown` in the page and `expected` on the API until they are equal.
async fn agree<F, Fut>(app: &App, what: &str, shown: &str, expected: F) -> Outcome
where
    F: Fn() -> Fut,
    Fut: Future<Output = Outcome<Value>>,
{
    let script = format!("(() => {{ {MONEY} return {shown}; }})()");
    let deadline = Instant::now() + LIMIT;
    loop {
        let (screen, server) = (app.page().evaluate(&script).await?, expected().await?);
        if screen == server {
            return Ok(());
        }
        if Instant::now() > deadline {
            return Err(format!(
                "{what} is out of sync at {}px\n  screen: {screen}\n  server: {server}",
                app.viewport.width
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn number(value: &Value) -> i64 {
    value.as_i64().unwrap_or_default()
}

/// The month on screen: to budget, the three totals, every visible category's row and the
/// Uncategorized pseudo row.
pub async fn month(app: &App, reader: &Reader, month: &str) -> Outcome {
    let shown = "({ to_budget: money(text(document, '#to-budget')), trio: [...document.querySelectorAll('.band .trio div')].map(d => money(d.lastChild.textContent)), unfiled: money(text(document, '#uncategorized-row .spent')), rows: [...document.querySelectorAll('[role=table] .tr:not(.pseudo)')].map(r => [text(r, '.name'), ...[...r.querySelectorAll('[role=cell]')].slice(0, 3).map(c => money(c.textContent))]) })";
    agree(app, &format!("the month {month}"), shown, || async {
        let data = reader.get(&format!("/months/{month}")).await?;
        let (summary, unfiled) = (&data["summary"], &data["uncategorized"]);
        let groups = data["groups"].as_array().into_iter().flatten();
        let visible = groups.filter(|group| group["hidden"] == false);
        let categories = visible.flat_map(|group| group["categories"].as_array().into_iter().flatten());
        let rows: Vec<Value> = categories
            .filter(|category| category["hidden"] == false)
            .map(|c| json!([c["name"], c["budgeted"], -number(&c["spent"]), c["balance"]]))
            .collect();
        Ok(json!({
            "to_budget": summary["to_budget"],
            "trio": [summary["total_income"], -number(&summary["total_budgeted"]), -number(&summary["total_spent"])],
            // The pseudo row shows only while the month has spending without a category.
            "unfiled": (number(&unfiled["count"]) > 0).then(|| -number(&unfiled["spent"])),
            "rows": rows,
        }))
    })
    .await
}

/// The transaction list on screen, newest first: payee, amount and account of each row.
pub async fn transactions(app: &App, reader: &Reader, query: &str) -> Outcome {
    let shown = "[...document.querySelectorAll('main#content button.tx')].map(r => [text(r, '.p'), money(text(r, '.a')), text(r, '.m')])";
    agree(app, &format!("the transactions {query}"), shown, || async {
        let data = reader.get(&format!("/transactions?size=50{query}")).await?;
        let items = data["items"].as_array().into_iter().flatten();
        let rows = items.map(|t| {
            let payee = t["payee_name"].as_str().filter(|name| !name.is_empty());
            json!([payee.unwrap_or("No payee"), t["amount"], t["account_name"]])
        });
        Ok(rows.collect())
    })
    .await
}

/// Every account on screen with its balance and whether it is closed, and the net cash.
pub async fn accounts(app: &App, reader: &Reader) -> Outcome {
    let shown = "({ rows: [...document.querySelectorAll('main#content .ac')].map(r => [text(r, '.nm'), money(text(r, '.bal')), r.classList.contains('off')]).sort(), net: text(document, '#net-cash') })";
    agree(app, "the accounts", shown, || async {
        let data = reader.get("/accounts").await?;
        let open = || {
            data.as_array()
                .into_iter()
                .flatten()
                .filter(|a| a["closed"] == false)
        };
        let all = data.as_array().into_iter().flatten();
        let mut rows: Vec<(String, i64, bool)> = all
            .map(|a| {
                (
                    a["name"].as_str().unwrap_or_default().to_owned(),
                    number(&a["balance"]),
                    a["closed"] == true,
                )
            })
            .collect();
        rows.sort();
        let net: i64 = open()
            .filter(|a| a["kind"] != "investment")
            .map(|a| number(&a["balance"]))
            .sum();
        // Net cash is written in whole units, cents dropped.
        let net = (open().count() > 0).then(|| group_thousands(net / 100));
        Ok(json!({ "rows": rows, "net": net }))
    })
    .await
}

/// `1234567` as the screen groups it, with the screen's minus.
fn group_thousands(units: i64) -> String {
    let digits = units.unsigned_abs().to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if units < 0 {
        format!("\u{2212}{out}")
    } else {
        out
    }
}

/// The payees on screen, in the server's order.
pub async fn payees(app: &App, reader: &Reader) -> Outcome {
    let shown = "[...document.querySelectorAll('main#content button.rw .p')].map(e => e.textContent.trim())";
    agree(app, "the payees", shown, || async {
        let data = reader.get("/payees").await?;
        let names = data
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| p["name"].clone());
        Ok(names.collect())
    })
    .await
}

/// The rules on screen: each one's two sentences.
pub async fn rules(app: &App, reader: &Reader) -> Outcome {
    let shown = "[...document.querySelectorAll('main#content .rw')].map(r => [text(r, '.p'), text(r, '.c')])";
    agree(app, "the rules", shown, || async {
        let data = reader.get("/rules").await?;
        let rules = data.as_array().into_iter().flatten();
        Ok(rules.map(|r| json!([r["summary"], r["outcome"]])).collect())
    })
    .await
}

/// The spending report on screen: each category's total over the six months it opens on.
pub async fn report(app: &App, reader: &Reader, from: &str, to: &str) -> Outcome {
    app.page()
        .evaluate("document.querySelector('.report-expand[aria-expanded=false]')?.click()")
        .await?;
    let shown = "[...document.querySelectorAll('.report-ranks .rank-row')].map(r => [text(r, '.nm'), r.dataset.minor]).sort()";
    agree(app, "the spending report", shown, || async {
        let data = reader
            .get(&format!("/reports/spending?from={from}&to={to}"))
            .await?;
        let series = data["categories"].as_array().into_iter().flatten();
        let mut rows: Vec<(String, String)> = series
            .map(|one| {
                let spent = one["spent"].as_array().into_iter().flatten();
                let total: i64 = spent.map(number).sum();
                let name = one["category_name"].as_str().unwrap_or_default();
                (name.to_owned(), total.to_string())
            })
            .collect();
        rows.sort();
        Ok(json!(rows))
    })
    .await
}

/// The live API keys on screen, by name, against the ones the server has not revoked.
pub async fn api_keys(app: &App, reader: &Reader) -> Outcome {
    let shown = "[...document.querySelectorAll('main#content button[aria-label^=\"Revoke \"]')].map(b => b.getAttribute('aria-label').slice(7)).sort()";
    agree(app, "the API keys", shown, || async {
        let data = reader.get("/api-keys?size=64").await?;
        let live = data
            .as_array()
            .into_iter()
            .flatten()
            .filter(|k| k["revoked_at"].is_null());
        let mut names: Vec<&str> = live.filter_map(|k| k["name"].as_str()).collect();
        names.sort_unstable();
        Ok(json!(names))
    })
    .await
}
