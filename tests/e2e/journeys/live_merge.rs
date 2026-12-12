//! Merging and splitting apart on the real backend, at a phone's and a desktop's width: a
//! duplicate merged from the sheet's candidates and undone from the toast, the same pair
//! merged by picking two rows and split apart from the sheet, and a pair the server refuses.
//! Another client seeds the household through the API; every step waits on what the screen
//! and a fresh GET show.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport, ensure};
use serde_json::{Value, json};

const CAFE: &str = "Lantern Cafe";
const BANK_TEXT: &str = "LANTERN CAFE 0412";
const VET: &str = "Harbor Vet";

/// The list's rows whose payee is `payee`, as an expression.
fn rows(payee: &str) -> String {
    format!(
        "[...document.querySelectorAll('main#content button.tx')].filter(r => r.querySelector('.p').textContent.trim() === {})",
        json!(payee)
    )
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

async fn no_sheet(app: &App) -> Outcome {
    app.page()
        .wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

/// `YYYY-MM-DD` on the browser's clock, `back` days ago.
async fn day(app: &App, back: u32) -> Outcome<String> {
    let script = format!(
        "(() => {{ const d = new Date(); d.setDate(d.getDate() - {back}); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); }})()"
    );
    app.page().text(&script).await
}

async fn entered(
    reader: &Reader,
    date: &str,
    account: &Value,
    payee: &str,
    amount: i64,
) -> Outcome {
    let data = json!({
        "date": date, "account_id": account, "payee_name": payee, "category_id": null,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    });
    reader.post("/transactions", data).await.map(|_| ())
}

/// Signs the owner in, names the first budget, and has another client enter the household:
/// a purchase three times over (as typed, as a bank words it, and a near miss two days
/// earlier) and one payee in two accounts.
async fn household(app: &App, reader: &Reader, token: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={token}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Home").await?;
    page.press("Create budget").await?;
    page.wait("document.querySelector('.app #to-budget')", "the month")
        .await?;
    let account = |name: &str, kind: &str| json!({"name": name, "kind": kind, "on_budget": true, "starting_balance": 0});
    let checking = reader
        .post("/accounts", account("Checking", "checking"))
        .await?;
    let savings = reader
        .post("/accounts", account("Savings", "savings"))
        .await?;
    let (today, earlier) = (day(app, 0).await?, day(app, 2).await?);
    entered(reader, &earlier, &checking["id"], CAFE, -1300).await?;
    entered(reader, &today, &checking["id"], BANK_TEXT, -1250).await?;
    entered(reader, &today, &checking["id"], CAFE, -1250).await?;
    entered(reader, &today, &checking["id"], VET, -9900).await?;
    entered(reader, &today, &savings["id"], VET, -9900).await?;
    page.click("nav a[href='/transactions']").await?;
    page.wait(&format!("{}.length === 2", rows(CAFE)), "the list")
        .await
}

/// What a fresh GET lists: how many transactions, and how many merges stand on them.
async fn stored(reader: &Reader, transactions: usize, merges: u64, label: &str) -> Outcome {
    let data = reader.get("/transactions?size=50").await?;
    let items = data["items"].as_array().cloned().unwrap_or_default();
    let standing: u64 = items
        .iter()
        .filter_map(|item| item["merged"]["count"].as_u64())
        .sum();
    ensure(
        (items.len(), standing) == (transactions, merges),
        &format!(
            "{label}: the server holds {} transactions and {standing} merges",
            items.len()
        ),
    )
}

/// Opens today's Lantern Cafe, the one that is not the near miss.
async fn open_cafe(app: &App) -> Outcome {
    let script = format!(
        "(() => {{ const r = {}.find(r => r.querySelector('.a').textContent.includes('12.50')); if (!r) return false; r.click(); return true; }})()",
        rows(CAFE)
    );
    app.page().wait(&script, "open the purchase").await?;
    app.page()
        .wait("document.querySelector('.sheet .pad')", "its sheet")
        .await
}

/// Merge with… ranks the twin over the near miss and says how far off that one is; one
/// press merges, and the toast's Undo brings the twin back.
async fn merge_from_candidates_then_undo(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    open_cafe(app).await?;
    page.press("Merge with\u{2026}").await?;
    let offered = "[...document.querySelectorAll('.sheet[aria-label=\"Merge with\"] .pick[role=list] button.rw')]";
    page.wait(&format!("{offered}.length === 2"), "two candidates")
        .await?;
    page.wait(
        &format!("['{BANK_TEXT}', 'Manual', '12.50', 'Checking'].every(t => {offered}[0].textContent.includes(t)) && !{offered}[0].querySelector('.off')"),
        "the exact twin is first, with its source and no difference",
    )
    .await?;
    page.wait(
        &format!("{offered}[1].querySelector('.off')?.textContent === '0.50 off, 2 days apart'"),
        "the near miss says how far off it is",
    )
    .await?;
    app.fits("live-candidates").await?;
    page.evaluate(&format!("{offered}[0].click()")).await?;
    no_sheet(app).await?;
    toast(app, "Merged into one").await?;
    page.wait(
        &format!(
            "{}.length === 0 && {}.some(r => r.querySelector('.tag')?.textContent === 'Merged')",
            rows(BANK_TEXT),
            rows(CAFE)
        ),
        "one row is left and carries the mark",
    )
    .await?;
    stored(reader, 4, 1, "after the merge").await?;
    app.fits("live-merged-undo-toast").await?;
    page.press("Undo").await?;
    toast(
        app,
        &format!("Split apart: {BANK_TEXT} \u{2212}12.50 is back"),
    )
    .await?;
    page.wait(
        &format!(
            "{}.length === 1 && !document.querySelector('main#content .tx .tag')",
            rows(BANK_TEXT)
        ),
        "the twin is back and nothing is marked",
    )
    .await?;
    stored(reader, 5, 0, "after the undo").await
}

/// Starts picking with `first` (a finger resting on it on a phone, Ctrl and a press on a
/// desktop), then presses `second`.
async fn pick_two(app: &App, first: &str, second: &str) -> Outcome {
    let page = app.page();
    let start = if app.is_phone() {
        "new PointerEvent('pointerdown', { bubbles: true, pointerType: 'touch' })"
    } else {
        "new MouseEvent('click', { bubbles: true, ctrlKey: true })"
    };
    page.evaluate(&format!("{first}.dispatchEvent({start})"))
        .await?;
    page.wait(
        "document.querySelector('#sel-count')?.textContent.trim() === '1 selected'",
        "the first row is picked and the bar shows",
    )
    .await?;
    // A tap as a finger makes it: down, up, then the click.
    page.evaluate(&format!(
        "(() => {{ const r = {second}; for (const kind of ['pointerdown', 'pointerup']) r.dispatchEvent(new PointerEvent(kind, {{ bubbles: true, pointerType: 'touch' }})); r.click(); }})()"
    ))
    .await?;
    page.wait(
        "document.querySelector('#sel-count')?.textContent.trim() === '2 selected' && document.querySelectorAll('main#content .tx[aria-pressed=true]').length === 2",
        "two rows are picked",
    )
    .await?;
    page.wait("!document.querySelector('.sheet')", "a pick opens no sheet")
        .await
}

/// The pair that was undone is no longer offered, so it is picked by hand in the list and
/// merged; the merged transaction's sheet explains Split apart, which brings the twin back.
async fn merge_two_picked_then_split_apart(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    let cafe = format!(
        "{}.find(r => r.querySelector('.a').textContent.includes('12.50'))",
        rows(CAFE)
    );
    pick_two(app, &cafe, &format!("{}[0]", rows(BANK_TEXT))).await?;
    app.fits("live-picked").await?;
    page.press("Merge").await?;
    toast(app, "Merged into one").await?;
    page.wait(
        &format!(
            "!document.querySelector('.pickbar') && {}.length === 0",
            rows(BANK_TEXT)
        ),
        "the two are one and the picking is over",
    )
    .await?;
    stored(reader, 4, 1, "after the picked merge").await?;
    open_cafe(app).await?;
    page.wait(
        "document.querySelector('#split-apart-hint')?.textContent.includes('Split apart brings back the transaction that was merged into this one.')",
        "the sheet says what Split apart does",
    )
    .await?;
    page.evaluate(
        "document.querySelector('#split-apart-hint').scrollIntoView({ block: 'center' })",
    )
    .await?;
    app.fits("live-split-apart").await?;
    page.press("Split apart").await?;
    toast(
        app,
        &format!("Split apart: {BANK_TEXT} \u{2212}12.50 is back"),
    )
    .await?;
    no_sheet(app).await?;
    page.wait(
        &format!(
            "{}.length === 1 && !document.querySelector('main#content .tx .tag')",
            rows(BANK_TEXT)
        ),
        "the twin is back",
    )
    .await?;
    stored(reader, 5, 0, "after the split-apart").await
}

/// One payee in two accounts is no transfer: the server refuses, the bar says why and keeps
/// the picks. With no candidate, Merge with… says so and how to pick by hand.
async fn refused_and_no_candidates(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    let vets = rows(VET);
    pick_two(app, &format!("{vets}[0]"), &format!("{vets}[1]")).await?;
    app.expect_refusal("/merge", 400);
    page.press("Merge").await?;
    page.wait(
        "document.querySelector('#sel-refused')?.textContent === 'Not merged. The two are in different accounts and are not the two sides of one transfer'",
        "the bar says why in plain words",
    )
    .await?;
    page.wait(
        "document.querySelectorAll('main#content .tx[aria-pressed=true]').length === 2",
        "the picks stay",
    )
    .await?;
    app.fits("live-refused").await?;
    page.press("Done").await?;
    page.wait("!document.querySelector('.pickbar')", "picking ends")
        .await?;
    stored(reader, 5, 0, "after the refusal").await?;
    page.evaluate(&format!("{vets}[0].click()")).await?;
    page.wait("document.querySelector('.sheet .pad')", "the sheet")
        .await?;
    page.press("Merge with\u{2026}").await?;
    page.wait(
        "document.querySelector('#merge-none')?.textContent.startsWith('No likely matches. To pick one yourself')",
        "no likely matches, and the way to pick by hand",
    )
    .await?;
    app.fits("live-no-candidates").await?;
    page.press("Cancel").await?;
    no_sheet(app).await
}

async fn run(viewport: Viewport) {
    let Some((app, reader, token)) = App::start_live(viewport).await else {
        return;
    };
    let outcome = async {
        household(&app, &reader, &token).await?;
        merge_from_candidates_then_undo(&app, &reader).await?;
        merge_two_picked_then_split_apart(&app, &reader).await?;
        refused_and_no_candidates(&app, &reader).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_merge_undo_and_split_apart_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_merge_undo_and_split_apart_on_a_desktop() {
    run(DESKTOP).await;
}
