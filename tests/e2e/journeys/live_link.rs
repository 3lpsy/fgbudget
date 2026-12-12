//! Linking two rows as one transfer on the real backend, at a phone's and a desktop's width:
//! a payment a bank would report from both accounts is linked from the sheet's candidates
//! and undone from the toast, then linked again by picking the two rows and split apart from
//! the sheet. Another client enters the two rows; every step waits on what the screen and a
//! fresh GET show.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport, ensure};
use serde_json::json;

const OUT: &str = "Card payment";
const ARRIVAL: &str = "Payment received";
const ROWS: &str = "[...document.querySelectorAll('main#content button.tx')]";
const UNLINKED: &str = "Split apart: two separate transactions again";

/// The list's rows whose payee is `payee`, as an expression.
fn rows(payee: &str) -> String {
    format!(
        "{ROWS}.filter(r => r.querySelector('.p').textContent.trim() === {})",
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

/// Signs the owner in, names the first budget, and has another client enter the payment as
/// a bank reports it: money out of Checking and the same money into the card, the same day.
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
    let card = reader.post("/accounts", account("Card", "credit")).await?;
    let today = page
        .text("(() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })()")
        .await?;
    for (account, payee, amount) in [(&checking, OUT, -25_000), (&card, ARRIVAL, 25_000)] {
        let data = json!({
            "date": today, "account_id": account["id"], "payee_name": payee, "category_id": null,
            "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
            "splits": [],
        });
        reader.post("/transactions", data).await?;
    }
    page.click("nav a[href='/transactions']").await?;
    page.wait(&format!("{ROWS}.length === 2"), "the list").await
}

/// What a fresh GET lists: two transactions, as the halves of one linked transfer or as two
/// plain ones nothing stands on.
async fn stored(reader: &Reader, is_linked: bool, label: &str) -> Outcome {
    let data = reader.get("/transactions?size=50").await?;
    let items = data["items"].as_array().cloned().unwrap_or_default();
    let halves = items.iter().filter(|item| {
        !item["transfer_account_id"].is_null() && item["merged"]["kind"] == "transfer"
    });
    let (halves, marked) = (
        halves.count(),
        items
            .iter()
            .filter(|item| !item["merged"].is_null())
            .count(),
    );
    let wanted = if is_linked { 2 } else { 0 };
    ensure(
        (items.len(), halves, marked) == (2, wanted, wanted),
        &format!(
            "{label}: the server holds {} transactions, {halves} linked halves and {marked} marks",
            items.len()
        ),
    )
}

/// Both rows read as a transfer and carry no mark of their own, or neither does.
async fn shown(app: &App, is_linked: bool, label: &str) -> Outcome {
    let transfers = format!(
        "{ROWS}.filter(r => r.querySelector('.c')?.textContent.includes('Credit payment'))"
    );
    let script = if is_linked {
        format!(
            "{ROWS}.length === 2 && {transfers}.length === 2 && !document.querySelector('main#content .tx .tag')"
        )
    } else {
        format!(
            "{transfers}.length === 0 && {}.length === 1 && {}.length === 1",
            rows(OUT),
            rows(ARRIVAL)
        )
    };
    app.page().wait(&script, label).await
}

/// Merge with… offers the arrival in the other account under its own heading; one press
/// links the two, both stay, and the toast's Undo makes them two plain rows again.
async fn link_from_candidates_then_undo(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    page.evaluate(&format!("{}[0].click()", rows(OUT))).await?;
    page.wait("document.querySelector('.sheet .pad')", "its sheet")
        .await?;
    page.press("Merge with\u{2026}").await?;
    let offered = "[...document.querySelectorAll('.sheet[aria-label=\"Merge with\"] .pick[aria-label=\"May be one transfer\"] button.rw')]";
    page.wait(
        &format!("document.querySelector('#merge-transfers')?.textContent.trim() === 'These may be one transfer' && {offered}.length === 1"),
        "the other half is offered under its own heading",
    )
    .await?;
    page.wait(
        &format!("['{ARRIVAL}', '250.00', 'Card, other account'].every(t => {offered}[0].textContent.includes(t)) && !document.querySelector('.sheet .pick[aria-label=\"Likely the same\"]')"),
        "it names its account as the other one, and nothing is offered as the same purchase",
    )
    .await?;
    app.fits("link-candidate").await?;
    page.evaluate(&format!("{offered}[0].click()")).await?;
    no_sheet(app).await?;
    toast(app, "Linked as one transfer").await?;
    shown(app, true, "both rows read as a transfer").await?;
    stored(reader, true, "after the link").await?;
    app.fits("link-linked").await?;
    page.press("Undo").await?;
    toast(app, UNLINKED).await?;
    shown(app, false, "both are plain rows again").await?;
    stored(reader, false, "after the undo").await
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
    .await
}

/// The pair that was undone is no longer offered, so the two rows are picked in the list:
/// money out of one account and into another, the bar offers to link them. The linked row's
/// sheet says what it is and what Split apart makes of it.
async fn link_two_picked_then_split_apart(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    pick_two(
        app,
        &format!("{}[0]", rows(OUT)),
        &format!("{}[0]", rows(ARRIVAL)),
    )
    .await?;
    let buttons =
        "[...document.querySelectorAll('.pickbar button')].map(b => b.textContent.trim())";
    page.wait(
        &format!("{buttons}.includes('Link as transfer') && !{buttons}.includes('Merge')"),
        "the bar offers to link the two, not to merge them",
    )
    .await?;
    app.fits("link-selected").await?;
    page.press("Link as transfer").await?;
    toast(app, "Linked as one transfer").await?;
    page.wait("!document.querySelector('.pickbar')", "the picking is over")
        .await?;
    shown(app, true, "both rows read as a transfer again").await?;
    stored(reader, true, "after the picked link").await?;
    page.evaluate(&format!("{ROWS}[0].click()")).await?;
    page.wait("document.querySelector('.sheet .pad')", "the sheet")
        .await?;
    page.wait(
        "(() => { const hint = document.querySelector('#split-apart-hint')?.textContent ?? ''; return hint.includes('Linked as a transfer') && hint.includes('Split apart makes these two separate transactions again.'); })()",
        "the sheet says it is linked and what Split apart does",
    )
    .await?;
    page.press("Split apart").await?;
    toast(app, UNLINKED).await?;
    no_sheet(app).await?;
    shown(app, false, "the two are plain rows once more").await?;
    stored(reader, false, "after the split-apart").await
}

async fn run(viewport: Viewport) {
    let Some((app, reader, token)) = App::start_live(viewport).await else {
        return;
    };
    let outcome = async {
        household(&app, &reader, &token).await?;
        link_from_candidates_then_undo(&app, &reader).await?;
        link_two_picked_then_split_apart(&app, &reader).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_link_transfer_undo_and_split_apart_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_link_transfer_undo_and_split_apart_on_a_desktop() {
    run(DESKTOP).await;
}
