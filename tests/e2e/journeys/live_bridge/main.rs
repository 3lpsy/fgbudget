//! A bank on the real backend, at a phone's and a desktop's width: connect it, link its
//! account, sync, see what it brought in the ledger, answer the inbox item and disconnect
//! the bank, each screen checked against a fresh GET. The server runs in this process
//! against loopback fakes.
pub(super) mod household;
use super::live::sync;

use super::live::steps::{go, no_sheet};
use fgbudget_bridge_fixtures::{bank_account, bank_transaction};
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport, real_ui_dir, same, skip};
use household::Household;
use serde_json::json;

/// `YYYY-MM-DD` of the browser's clock, `back` days ago.
async fn day(app: &App, back: u32) -> Outcome<String> {
    let script = format!(
        "(() => {{ const d = new Date(Date.now() - {back} * 864e5); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); }})()"
    );
    app.page().text(&script).await
}

/// Signs in, names the first budget and enters the account the bank will feed.
async fn begin(app: &App, reader: &Reader, session: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={session}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Home").await?;
    page.press("Create budget").await?;
    page.wait(
        "document.querySelector('.app #to-budget')",
        "the new budget's month",
    )
    .await?;
    go(app, "/accounts").await?;
    page.press("Add account").await?;
    page.edit("#account-name", "Checking").await?;
    page.edit("#account-balance", "500").await?;
    page.evaluate("[...document.querySelectorAll('.sheet .foot button')].find(b => b.textContent.trim() === 'Add account').click()").await?;
    page.see("Added Checking").await?;
    no_sheet(app).await?;
    sync::accounts(app, reader).await
}

/// The setup token is claimed, the bank's one account is offered and linked to Checking.
async fn connect_and_link(app: &App, house: &Household, reader: &Reader) -> Outcome {
    let page = app.page();
    let purchase = bank_transaction("T-1", &day(app, 1).await?, "-12.34", "Pelican Grocery");
    let offered = bank_account("ACT-1", "Everyday Checking", "487.66", vec![purchase]);
    house.bank.set_accounts(vec![offered]);
    page.press("Connect").await?;
    page.edit("#setup-token", &house.bank.token()).await?;
    app.fits("bank-token").await?;
    page.click(".sheet .foot button").await?;
    page.see("Everyday Checking").await?;
    app.choose_named("#link-0", "Checking").await?;
    // A week fits one request to the bank; the default 90 days would take two.
    page.edit("#link-start-0", &day(app, 7).await?).await?;
    app.fits("bank-links").await?;
    page.press("Link").await?;
    page.see("Linked 1 account").await?;
    no_sheet(app).await?;
    let banks = reader.get("/bank-connections").await?;
    same(
        banks["connections"][0]["account_ids"]
            .as_array()
            .map(Vec::len),
        Some(1),
        "linked accounts",
    )?;
    app.fits("bank-linked").await
}

/// The sync is asked for once; the page then catches up with what it brought on its own.
async fn sync_now(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    page.press("Sync now").await?;
    // The line follows the banks: it says how the sync ended once none of them is syncing.
    page.wait(
        "document.querySelector('#sync-note')?.textContent === 'Synced just now'",
        "the line says the sync ended",
    )
    .await?;
    // Checking was 500.00 and the bank's purchase takes 12.34, with nothing pressed since.
    page.wait(
        "[...document.querySelectorAll('.ac .bal')].some(e => e.textContent.trim() === '487.66')",
        "the imported purchase reaches the balance",
    )
    .await?;
    sync::accounts(app, reader).await?;
    page.see("Harbor Credit Union").await?;
    // Under the connection: the institution's line and its account with the bank's balance.
    page.wait(
        "[...document.querySelectorAll('.bk .bki')].some(e => e.textContent.trim() === 'Harbor Credit Union: 1 account') && [...document.querySelectorAll('.bk .bka .n')].some(e => e.textContent.trim() === '487.66')",
        "the institution's line and the bank's balance under the connection",
    )
    .await?;
    app.fits("bank-synced").await?;
    go(app, "/transactions").await?;
    sync::transactions(app, reader, "").await?;
    page.see("Pelican Grocery").await?;
    app.fits("bank-transactions").await
}

/// The purchase waits in the inbox with the model's suggestion, and accepting it files it.
async fn answer_inbox(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    go(app, "/inbox").await?;
    page.see("Pelican Grocery").await?;
    page.see("Food").await?;
    app.fits("bank-inbox").await?;
    page.press("Accept").await?;
    page.see("All caught up").await?;
    let counts = reader.get("/inbox/counts").await?;
    same(counts["total"].clone(), json!(0), "items left in the inbox")?;
    let ledger = reader.get("/transactions?size=50").await?;
    let filed = ledger["items"].as_array().into_iter().flatten();
    let filed = filed.filter(|t| t["payee_name"] == "Pelican Grocery");
    let categories: Vec<_> = filed.map(|t| t["category_name"].clone()).collect();
    same(categories, vec![json!("Food")], "the purchase's category")?;
    go(app, "/").await?;
    let month = app.page().text("(() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0'); })()").await?;
    sync::month(app, reader, &month).await?;
    go(app, "/settings").await?;
    page.see("invented-model").await?;
    app.fits("bank-settings").await
}

/// Disconnecting is apart from "Link" and asks first; the account it fed is manual again
/// and keeps what the bank brought.
async fn disconnect(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    go(app, "/accounts").await?;
    page.press("Manage Harbor Credit Union").await?;
    page.see("Feeds Checking").await?;
    page.press("Disconnect this bank\u{2026}").await?;
    page.see("Disconnect Harbor Credit Union?").await?;
    app.fits("bank-disconnect-question").await?;
    page.press("Disconnect").await?;
    page.see("Disconnected Harbor Credit Union").await?;
    no_sheet(app).await?;
    let banks = reader.get("/bank-connections").await?;
    same(
        banks["connections"].as_array().map(Vec::len),
        Some(0),
        "connections left",
    )?;
    page.wait(
        "[...document.querySelectorAll('.ac .st')].every(e => e.textContent.trim().startsWith('Not linked'))",
        "the account is manual again",
    )
    .await?;
    sync::accounts(app, reader).await?;
    go(app, "/transactions").await?;
    page.see("Pelican Grocery").await?;
    app.fits("bank-disconnected").await
}

async fn run(viewport: Viewport) {
    let Some(ui_dir) = real_ui_dir() else {
        skip("no web UI bundle (dist/app/, dist/ or FGBUDGET_E2E_LIVE_UI_DIR)");
        return;
    };
    let house = Household::start(&ui_dir).await;
    let (session, key) = house.tokens().await;
    let reader = Reader::new(&house.origin, key);
    let Some(app) = App::over(&house.origin, viewport).await else {
        return;
    };
    let told = async {
        begin(&app, &reader, &session).await?;
        let groups = reader.get("/category-groups").await?;
        let categories = groups.as_array().into_iter().flatten();
        let mut categories =
            categories.flat_map(|g| g["categories"].as_array().into_iter().flatten());
        let food = categories
            .find(|c| c["name"] == "Food")
            .ok_or("no Food category")?;
        let reply = json!({"category": food["id"], "confidence": 92, "reason": "A grocer"});
        house.model.reply("category_choice", reply);
        connect_and_link(&app, &house, &reader).await?;
        sync_now(&app, &reader).await?;
        answer_inbox(&app, &reader).await?;
        disconnect(&app, &reader).await
    }
    .await;
    app.finish(told).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn a_bank_on_the_real_backend_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn a_bank_on_the_real_backend_on_a_desktop() {
    run(DESKTOP).await;
}
