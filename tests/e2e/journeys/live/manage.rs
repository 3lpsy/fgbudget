//! The rarer pages: an account closed and reopened, payees merged, a rule, the report, the
//! parts this server does not serve, a change from another client, keys and the way out.
use fgbudget_e2e::{Outcome, same};
use serde_json::json;

use super::steps::{go, no_sheet};
use super::{Journey, sync};

/// Savings is closed into Checking, which takes its balance, and reopened.
pub async fn close_and_reopen(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/accounts").await?;
    sync::accounts(app, &journey.reader).await?;
    page.press("Edit Savings").await?;
    app.fits("account-edit").await?;
    page.press("Close this account\u{2026}").await?;
    app.choose_named("#close-transfer", "Checking").await?;
    app.fits("account-close").await?;
    page.press("Close account").await?;
    page.see("Closed Savings").await?;
    no_sheet(app).await?;
    sync::accounts(app, &journey.reader).await?;
    app.fits("accounts-closed").await?;
    page.press("Reopen Savings").await?;
    page.see("Reopened Savings").await?;
    sync::accounts(app, &journey.reader).await
}

/// The misspelt cafe is folded into the right one; its transaction follows.
pub async fn payees(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/payees").await?;
    sync::payees(app, &journey.reader).await?;
    app.fits("payees").await?;
    page.evaluate("[...document.querySelectorAll('button.rw')].find(b => b.querySelector('.p')?.textContent === 'Lantern Caffe').click()").await?;
    app.pick("#merge-into", "lant", "Lantern Cafe").await?;
    app.fits("payee-merge").await?;
    page.press("Merge").await?;
    page.see("Merged Lantern Caffe into Lantern Cafe").await?;
    no_sheet(app).await?;
    sync::payees(app, &journey.reader).await?;
    go(app, "/transactions").await?;
    sync::transactions(app, &journey.reader, "").await
}

/// A rule files the cafe under Dining out and is listed in the server's words.
pub async fn rules(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/rules").await?;
    sync::rules(app, &journey.reader).await?;
    app.fits("rules-empty").await?;
    page.press("New rule").await?;
    app.pick("#condition-value-0", "lant", "Lantern Cafe")
        .await?;
    page.click("#action-summary-0").await?;
    app.pick("#action-value-0", "din", "Dining out").await?;
    app.fits("rule-editor").await?;
    page.press("Add rule").await?;
    page.see("Rule added").await?;
    no_sheet(app).await?;
    sync::rules(app, &journey.reader).await?;
    page.see("Payee is Lantern Cafe").await?;
    app.fits("rules").await
}

/// The report shows what was spent, category by category.
pub async fn reports(journey: &Journey) -> Outcome {
    let app = &journey.app;
    go(app, "/reports").await?;
    app.page().see("Spending by category").await?;
    let from = app.page().text("(() => { const d = new Date(); d.setDate(1); d.setMonth(d.getMonth() - 5); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0'); })()").await?;
    sync::report(app, &journey.reader, &from, &journey.month).await?;
    app.fits("reports").await
}

/// Bank sync, the inbox and receipts are not served: each says so calmly, and none is asked for.
pub async fn not_set_up(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/accounts").await?;
    page.wait(
        "document.querySelector('#banks-off')",
        "the accounts page says bank sync is off",
    )
    .await?;
    let offered = page.evaluate("[...document.querySelectorAll('button')].filter(b => ['Sync now', 'Connect', 'Manage', 'Reconnect'].includes(b.textContent.trim())).length").await?;
    same(offered, json!(0), "bank controls without bank sync")?;
    app.fits("accounts-bank-off").await?;
    go(app, "/inbox").await?;
    page.see("The inbox is off").await?;
    same(
        page.evaluate("!!document.querySelector('.empty.err')")
            .await?,
        json!(false),
        "an error state on the inbox",
    )?;
    app.fits("inbox").await?;
    go(app, "/settings").await?;
    page.wait(
        "document.querySelector('#banks-off') && document.querySelector('#ai-categorization .sec .n')?.textContent === 'Off'",
        "bank sync and the model say they are off",
    )
    .await?;
    app.fits("settings").await
}

/// The notifications and the server's log load from the real server without an error state.
pub async fn observed(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    for (path, step) in [("/notifications", "notifications"), ("/logs", "logs")] {
        go(app, path).await?;
        page.wait(
            "!document.querySelector('main#content .skel')",
            "the page finishes loading",
        )
        .await?;
        let failed = page
            .evaluate("!!document.querySelector('.empty.err')")
            .await?;
        same(failed, json!(false), &format!("an error state on {path}"))?;
        app.fits(step).await?;
    }
    // One account's own page, and on a phone the page the rarer ones hang from.
    go(app, "/accounts").await?;
    page.click("main#content .ac a.nm").await?;
    page.wait(
        "document.querySelector('.band.acct') && document.querySelector('button.tx')",
        "the account's transactions",
    )
    .await?;
    app.fits("account").await?;
    if app.is_phone() {
        page.click("nav a[href='/more']").await?;
        page.wait("location.pathname === '/more'", "the More page")
            .await?;
        app.fits("more").await?;
    }
    Ok(())
}

/// A transaction entered elsewhere shows once the window is looked at again, without a reload.
pub async fn another_client(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/transactions").await?;
    sync::transactions(app, &journey.reader, "").await?;
    let accounts = journey.reader.get("/accounts").await?;
    let checking = accounts
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"] == "Checking");
    let checking = checking.ok_or("no Checking account")?["id"].clone();
    let today = page.text("(() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })()").await?;
    let entered = json!({
        "date": today, "account_id": checking, "payee_name": "Harbor Hardware",
        "category_id": null, "amount": -1875, "notes": "", "cleared": false,
        "transfer_account_id": null, "splits": [],
    });
    journey.reader.post("/transactions", entered).await?;
    page.evaluate("window.dispatchEvent(new Event('focus'))")
        .await?;
    sync::transactions(app, &journey.reader, "").await?;
    page.see("Harbor Hardware").await
}

/// Spending without a category is the month's Uncategorized row and a marked row of the
/// report, each agreeing with the API; the row's name leads to the rows to file.
pub async fn uncategorized(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/").await?;
    page.wait(
        "document.querySelector('#uncategorized-row .tag')",
        "the Uncategorized row",
    )
    .await?;
    sync::month(app, &journey.reader, &journey.month).await?;
    let cells = page.evaluate("[...document.querySelectorAll('#uncategorized-row [role=cell]')].slice(0, 3).map(c => c.textContent.trim() === 'none')").await?;
    same(
        cells,
        json!([true, false, true]),
        "nothing budgeted or left",
    )?;
    app.fits("month-uncategorized").await?;

    go(app, "/reports").await?;
    page.wait(
        "document.querySelector('#rank-unfiled') && document.querySelector('#report-unfiled a')",
        "uncategorized spending in the report",
    )
    .await?;
    let last = page.evaluate("[...document.querySelectorAll('.report-ranks .rank-row')].at(-1).id === 'rank-unfiled' && document.querySelectorAll('.report-months.five [role=columnheader]').length === 5").await?;
    same(
        last,
        json!(true),
        "the pseudo row closes the ranking and has its column",
    )?;
    let from = page.text("(() => { const d = new Date(); d.setDate(1); d.setMonth(d.getMonth() - 5); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0'); })()").await?;
    sync::report(app, &journey.reader, &from, &journey.month).await?;
    app.fits("report-uncategorized").await?;

    go(app, "/").await?;
    page.click("#uncategorized-row a.name").await?;
    page.wait(
        "location.pathname === '/transactions' && location.search.includes('needs=category') && document.querySelectorAll('.chip[aria-pressed=true]').length === 2",
        "the rows to file, this month",
    )
    .await?;
    page.see("Harbor Hardware").await?;
    let filed = page.evaluate("[...document.querySelectorAll('main#content button.tx')].every(r => r.querySelector('.c.todo'))").await?;
    same(filed, json!(true), "only rows that need a category")?;
    app.fits("transactions-unfiled").await
}

/// With FGBUDGET_E2E_COMPAT_WORK set, upstream's own client downloads the budget this journey
/// made in the browser, must read what the API reports, and adds a transaction the page then
/// shows. Unset, as in CI, where `upstream_client.rs` runs the check once: nothing runs.
pub async fn upstream_client(journey: &Journey) -> Outcome {
    let Some(work) = std::env::var_os("FGBUDGET_E2E_COMPAT_WORK") else {
        return Ok(());
    };
    let work = std::path::Path::new(&work).join(journey.app.viewport.name);
    let session = journey.reader.get("/session").await?;
    let budget = session["budgets"][0]["id"].as_str().ok_or("no budget")?;
    // The check makes a budget of its own first, so from here the one read is named.
    journey.reader.name_budget(budget);
    tokio::task::block_in_place(|| journey.reader.upstream_check(&work, budget))?;
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/transactions").await?;
    page.evaluate("window.dispatchEvent(new Event('focus'))")
        .await?;
    sync::transactions(app, &journey.reader, "").await?;
    go(app, "/accounts").await?;
    sync::accounts(app, &journey.reader).await?;
    go(app, "/").await?;
    sync::month(app, &journey.reader, &journey.month).await
}

/// A read-only key is made, its secret shown once, then revoked.
pub async fn api_keys(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/settings").await?;
    sync::api_keys(app, &journey.reader).await?;
    page.press("New key").await?;
    page.edit("#key-name", "Journey script").await?;
    page.press("Make key").await?;
    page.wait(
        "document.querySelector('#key-secret')?.textContent.startsWith('fgb_')",
        "the secret once",
    )
    .await?;
    app.fits("api-key-made").await?;
    page.press("Done").await?;
    page.wait(
        "!document.querySelector('#key-secret')",
        "the secret is gone",
    )
    .await?;
    sync::api_keys(app, &journey.reader).await?;
    page.see("Journey script").await?;
    page.press("Revoke Journey script").await?;
    page.evaluate("[...document.querySelectorAll('.rw.confirm .btn')].find(b => b.textContent.trim() === 'Revoke').click()").await?;
    page.see("Key revoked").await?;
    sync::api_keys(app, &journey.reader).await?;
    page.wait(
        "!document.body.innerText.includes('Journey script')",
        "the key leaves the list",
    )
    .await
}

/// Signing out ends the session on the server and leaves only the gate.
pub async fn sign_out(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    page.press("Sign out").await?;
    page.wait(
        "document.querySelector('main.gate') && !document.querySelector('.app')",
        "the sign-in gate",
    )
    .await?;
    page.see("You are signed out.").await?;
    same(
        page.evaluate("sessionStorage.getItem('fgbudget.token')")
            .await?,
        json!(null),
        "the token kept after signing out",
    )?;
    app.fits("signed-out").await
}
