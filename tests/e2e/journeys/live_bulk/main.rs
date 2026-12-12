//! Changing many at once on the real backend, at a phone's and a desktop's width: a bank
//! sync brings seven purchases; Accept changes asks first and files four, one is selected
//! and dismissed, Accept always files the last payee's two with a rule and is undone; then everything a search matches in the ledger, more than the list
//! shows, is recategorized in one write, a rule is offered for its one payee, and Undo
//! puts every row back. Each screen is checked against a fresh GET.

use super::live::steps::{go, no_sheet};
use super::live_bridge::household::Household;
use fgbudget_bridge_fixtures::{bank_account, bank_transaction};
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport, real_ui_dir, same, skip};
use serde_json::{Value, json};

const BOUGHT: [&str; 7] = [
    "Pelican Grocery",
    "Harbor Vet",
    "Lantern Cafe",
    "Tidewater Books",
    "Juniper Hardware",
    "Corner Bakery",
    "Harbor Vet",
];
const MARKET: &str = "Quay Market";
/// More than one page of the list, so "All matching" means rows that are not on screen.
const MARKET_ROWS: usize = 55;

/// `YYYY-MM-DD` of the browser's clock, `back` days ago.
async fn day(app: &App, back: u32) -> Outcome<String> {
    let script = format!(
        "(() => {{ const d = new Date(Date.now() - {back} * 864e5); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); }})()"
    );
    app.page().text(&script).await
}

async fn toast(app: &App, text: &str) -> Outcome {
    let script = format!(
        "[...document.querySelectorAll('.toast')].some(e => e.textContent.includes({}))",
        json!(text)
    );
    app.page()
        .wait(&script, &format!("the toast says {text}"))
        .await
}

async fn selected(app: &App, line: &str) -> Outcome {
    let script = format!(
        "document.querySelector('#sel-count')?.textContent.trim() === {}",
        json!(line)
    );
    app.page()
        .wait(&script, &format!("the bar says {line}"))
        .await
}

/// Signs in, names the first budget, and links the bank's account to a Checking that
/// another client entered; the sync then brings seven purchases the model is sure about.
async fn begin(app: &App, house: &Household, reader: &Reader, session: &str) -> Outcome<Value> {
    let page = app.page();
    page.load(
        &format!("/#token={session}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Home").await?;
    page.press("Create budget").await?;
    page.wait("document.querySelector('.app #to-budget')", "the month")
        .await?;
    let account =
        json!({"name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0});
    let checking = reader.post("/accounts", account).await?;
    let groups = reader.get("/category-groups").await?;
    let categories = groups.as_array().into_iter().flatten();
    let mut categories = categories.flat_map(|g| g["categories"].as_array().into_iter().flatten());
    let food = categories
        .find(|c| c["name"] == "Food")
        .ok_or("no Food category")?
        .clone();
    let reply = json!({"category": food["id"], "confidence": 92, "reason": "Looks like it"});
    house.model.reply("category_choice", reply);
    let yesterday = day(app, 1).await?;
    let rows = BOUGHT.iter().enumerate().map(|(index, payee)| {
        bank_transaction(
            &format!("T-{index}"),
            &yesterday,
            &format!("-1{index}.00"),
            payee,
        )
    });
    let offered = bank_account("ACT-1", "Everyday Checking", "400.00", rows.collect());
    house.bank.set_accounts(vec![offered]);
    go(app, "/accounts").await?;
    page.press("Connect").await?;
    page.edit("#setup-token", &house.bank.token()).await?;
    page.click(".sheet .foot button").await?;
    page.see("Everyday Checking").await?;
    app.choose_named("#link-0", "Checking").await?;
    page.edit("#link-start-0", &day(app, 7).await?).await?;
    page.press("Link").await?;
    page.see("Linked 1 account").await?;
    no_sheet(app).await?;
    page.press("Sync now").await?;
    page.wait(
        "document.querySelector('#sync-note')?.textContent === 'Synced just now'",
        "the sync ended",
    )
    .await?;
    // Older than the bank's rows: a first page of only the market proves the search landed,
    // and "All matching" applies to the query the rows answer, not to the search box.
    let earlier = day(app, 2).await?;
    for _ in 0..MARKET_ROWS {
        let entry = json!({
            "date": earlier, "account_id": checking["id"], "payee_name": MARKET, "category_id": null,
            "amount": -700, "notes": "", "cleared": false, "transfer_account_id": null, "splits": [],
        });
        reader.post("/transactions", entry).await?;
    }
    Ok(food)
}

/// How many transactions the server files under `category`, and how many items wait.
async fn stored(
    reader: &Reader,
    category: &Value,
    filed: usize,
    waiting: u64,
    label: &str,
) -> Outcome {
    let ledger = reader.get("/transactions?size=500").await?;
    let rows = ledger["items"].as_array().into_iter().flatten();
    let count = rows.filter(|row| row["category_id"] == *category).count();
    same(count, filed, &format!("{label}: rows filed"))?;
    let counts = reader.get("/inbox/counts").await?;
    same(
        counts["total"].clone(),
        json!(waiting),
        &format!("{label}: items waiting"),
    )
}

/// The card whose payee is `payee`, as an expression.
fn card(payee: &str) -> String {
    format!(
        "[...document.querySelectorAll('.cards .item')].find(c => c.querySelector('.head .trunc')?.textContent.trim() === {})",
        json!(payee)
    )
}

/// Accept changes asks first, with a tick a row: three are left out and four filed. A hold
/// on a phone, Ctrl with a press on a desktop, selects the bakery, which is dismissed after
/// the same question. Accept always says the rule it makes and what else it files, files
/// both of the vet's, and its Undo takes the categories and the rule away again.
async fn answer_the_inbox(app: &App, reader: &Reader, food: &Value) -> Outcome {
    let page = app.page();
    go(app, "/inbox").await?;
    let cards = "document.querySelectorAll('.cards .item')";
    page.wait(&format!("{cards}.length === 7"), "seven items wait")
        .await?;
    page.wait(
        "document.querySelector('#accept-changes')?.textContent.replace(/\\s+/g, ' ').trim() === 'Accept changes 7' && document.querySelector('#accept-changes').getBoundingClientRect().top < document.querySelector('.cards').getBoundingClientRect().top",
        "Accept changes stands in the filter row with its count",
    )
    .await?;
    app.fits("inbox-accept-changes").await?;
    page.click("#accept-changes").await?;
    let rows = "[...document.querySelectorAll('.sheet .pick.confirm [role=checkbox]')]";
    page.wait(
        &format!("{rows}.length === 7 && {rows}.every(r => r.getAttribute('aria-checked') === 'true' && r.textContent.includes('Food'))"),
        "the sheet lists every row with its category, ticked",
    )
    .await?;
    page.evaluate(&format!(
        "{rows}.filter(r => ['Corner Bakery', 'Harbor Vet'].some(p => r.textContent.includes(p))).forEach(r => r.click())"
    ))
    .await?;
    page.wait(
        &format!("{rows}.filter(r => r.getAttribute('aria-checked') === 'false').length === 3"),
        "three rows are left out",
    )
    .await?;
    app.fits("inbox-confirm").await?;
    page.press("File 4").await?;
    toast(app, "Filed 4").await?;
    no_sheet(app).await?;
    page.wait(&format!("{cards}.length === 3"), "three items are left")
        .await?;
    stored(reader, &food["id"], 4, 3, "after Accept changes").await?;

    let start = if app.is_phone() {
        "new PointerEvent('pointerdown', { bubbles: true, pointerType: 'touch' })"
    } else {
        "new MouseEvent('click', { bubbles: true, ctrlKey: true })"
    };
    page.evaluate(&format!("{}.dispatchEvent({start})", card("Corner Bakery")))
        .await?;
    selected(app, "1 item selected").await?;
    app.fits("bulk-inbox-selected").await?;
    page.press("Dismiss").await?;
    page.press("Dismiss 1").await?;
    toast(app, "Dismissed 1").await?;
    no_sheet(app).await?;
    page.press("Done").await?;
    page.wait(
        &format!("{cards}.length === 2 && !document.querySelector('.pickbar')"),
        "the vet's two are left and the selecting is over",
    )
    .await?;
    stored(reader, &food["id"], 4, 2, "after the dismissal").await?;

    page.evaluate(&format!(
        "[...{}.querySelectorAll('button')].find(b => b.textContent.trim() === 'Accept always').click()",
        card("Harbor Vet")
    ))
    .await?;
    page.wait(
        "[...document.querySelectorAll('.item .hint.ask')].some(p => p.textContent === 'Always file Harbor Vet under Food, and 1 more now?')",
        "it says the rule and what else it files",
    )
    .await?;
    app.fits("inbox-accept-always").await?;
    page.press("Always file").await?;
    toast(app, "Filed 2 under Food, now and from now on").await?;
    page.see("All caught up").await?;
    stored(reader, &food["id"], 6, 0, "after Accept always").await?;
    let rules = reader.get("/rules").await?;
    same(rules.as_array().map(Vec::len), Some(1), "the rule it made")?;
    page.press("Undo").await?;
    toast(app, "Put back 2").await?;
    let rules = reader.get("/rules").await?;
    same(
        rules.as_array().map(Vec::len),
        Some(0),
        "rules after the undo",
    )?;
    let ledger = reader.get("/transactions?size=500").await?;
    let rows = ledger["items"].as_array().into_iter().flatten();
    let count = rows.filter(|row| row["category_id"] == food["id"]).count();
    same(count, 4, "rows filed after the undo")
}

/// A search narrows the ledger to more rows than it shows; All matching means all of them,
/// one category files them, a rule is offered for their one payee, and Undo puts them back.
async fn recategorize_by_filter_and_undo(app: &App, reader: &Reader, food: &Value) -> Outcome {
    let page = app.page();
    go(app, "/transactions").await?;
    page.edit("#tx-search", MARKET).await?;
    page.wait(
        &format!("document.querySelectorAll('main#content button.tx').length === 50 && [...document.querySelectorAll('main#content button.tx .p')].every(p => p.textContent.trim() === {})", json!(MARKET)),
        "the first fifty of the search",
    )
    .await?;
    page.press("Select").await?;
    selected(app, "Select rows").await?;
    page.press("All matching").await?;
    selected(app, "Everything that matches is selected").await?;
    page.wait(
        "document.querySelectorAll('main#content .tx[aria-pressed=true]').length === 50",
        "every row on screen is marked",
    )
    .await?;
    app.fits("bulk-ledger-selected").await?;
    app.pick_to_act("#sel-category", "foo", "Food").await?;
    toast(app, &format!("Categorized {MARKET_ROWS}")).await?;
    page.wait(
        &format!("document.querySelector('#sel-always')?.textContent.includes('Always file {MARKET} under Food?')"),
        "a rule is offered for the one payee",
    )
    .await?;
    stored(
        reader,
        &food["id"],
        4 + MARKET_ROWS,
        0,
        "after the recategorize",
    )
    .await?;
    app.fits("bulk-ledger-done").await?;
    page.press("Undo").await?;
    toast(app, &format!("Put back {MARKET_ROWS}")).await?;
    stored(reader, &food["id"], 4, 0, "after the undo").await?;
    page.wait(
        "[...document.querySelectorAll('main#content button.tx .c')].every(c => c.textContent.includes('Needs a category'))",
        "the rows need a category again",
    )
    .await?;
    page.press("Always do this").await?;
    toast(app, &format!("From now on {MARKET} is filed under Food")).await?;
    let rules = reader.get("/rules").await?;
    same(rules.as_array().map(Vec::len), Some(1), "rules made")?;
    page.press("Done").await?;
    page.wait("!document.querySelector('.pickbar')", "the selecting ends")
        .await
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
        let food = begin(&app, &house, &reader, &session).await?;
        answer_the_inbox(&app, &reader, &food).await?;
        recategorize_by_filter_and_undo(&app, &reader, &food).await
    }
    .await;
    app.finish(told).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_bulk_inbox_and_ledger_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_bulk_inbox_and_ledger_on_a_desktop() {
    run(DESKTOP).await;
}
