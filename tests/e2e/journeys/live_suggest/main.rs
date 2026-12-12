//! Asking the model for a category on the real backend, at a phone's and a desktop's width:
//! the sheet's sparkle fills an empty category field and says why, a model that cannot be
//! reached is said in the server's words and changes nothing, and two selected rows are
//! asked about together, reviewed, filed in one go and put back by Undo. The model is a
//! loopback fake; each screen is checked against a fresh GET.

use super::live::steps::{go, no_sheet, open_row};
use super::live_bridge::household::Household;
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport, real_ui_dir, same, skip};
use serde_json::{Value, json};

const GROCER: &str = "Pelican Grocery";
const VET: &str = "Harbor Vet";
const CAFE: &str = "Lantern Cafe";
const LINE: &str = "document.querySelector('#tx-suggested')";

async fn toast(app: &App, text: &str) -> Outcome {
    let script = format!(
        "[...document.querySelectorAll('.toast')].some(e => e.textContent.includes({}))",
        json!(text)
    );
    app.page()
        .wait(&script, &format!("the toast says {text}"))
        .await
}

/// The list's first row whose payee is `payee`, as an expression.
fn row(payee: &str) -> String {
    format!(
        "[...document.querySelectorAll('main#content button.tx')].find(r => r.querySelector('.p').textContent.trim() === {})",
        json!(payee)
    )
}

/// Signs in, names the first budget, and has another client enter three purchases nobody
/// gave a category. Answers the Food category.
async fn begin(app: &App, reader: &Reader, session: &str) -> Outcome<Value> {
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
    let today = page
        .text("(() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })()")
        .await?;
    for (payee, amount) in [(GROCER, -1234), (VET, -9900), (CAFE, -450)] {
        let entry = json!({
            "date": today, "account_id": checking["id"], "payee_name": payee, "category_id": null,
            "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null, "splits": [],
        });
        reader.post("/transactions", entry).await?;
    }
    go(app, "/transactions").await?;
    page.wait(
        "document.querySelectorAll('main#content button.tx').length === 3",
        "the three purchases",
    )
    .await?;
    Ok(food)
}

/// How many transactions the server files under `category`.
async fn stored(reader: &Reader, category: &Value, filed: usize, label: &str) -> Outcome {
    let ledger = reader.get("/transactions?size=50").await?;
    let rows = ledger["items"].as_array().into_iter().flatten();
    let count = rows.filter(|row| row["category_id"] == *category).count();
    same(count, filed, &format!("{label}: rows filed"))
}

/// The sparkle beside the category asks the model: its category goes into the empty field,
/// the line says why and how sure, nothing is stored until Save.
async fn fill_from_the_sheet(
    app: &App,
    house: &Household,
    reader: &Reader,
    food: &Value,
) -> Outcome {
    let page = app.page();
    let reply = json!({"category": food["id"], "confidence": 92, "reason": "Looks like groceries"});
    house.model.reply("category_choice", reply);
    open_row(app, GROCER).await?;
    page.wait(
        "document.querySelector('#tx-suggest')?.getAttribute('aria-label') === 'Suggest a category'",
        "the sheet offers to ask the model",
    )
    .await?;
    page.click("#tx-suggest").await?;
    page.wait(
        &format!("(() => {{ const text = {LINE}?.textContent ?? ''; return text.includes('Suggested: Food. Looks like groceries') && {LINE}.querySelector('.tag')?.textContent.trim() === 'sure'; }})()"),
        "the line names the category, the reason and that the model is sure",
    )
    .await?;
    page.wait(
        "document.querySelector('#tx-category')?.textContent.trim() === 'Food' && document.querySelector('.fld.sugfld.on') && !document.querySelector('#tx-use-suggestion')",
        "the empty field holds the suggestion and is marked as suggested",
    )
    .await?;
    stored(reader, &food["id"], 0, "before the save").await?;
    page.evaluate(&format!("{LINE}.scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("suggest-filled").await?;
    page.press("Save").await?;
    no_sheet(app).await?;
    page.wait(
        &format!(
            "{}?.querySelector('.c')?.textContent.trim() === 'Food'",
            row(GROCER)
        ),
        "the row is filed under Food",
    )
    .await?;
    stored(reader, &food["id"], 1, "after the save").await
}

/// A model that cannot be reached: the line says so in the server's words, the field stays
/// empty, and the sparkle can be pressed again.
async fn model_down(app: &App, house: &Household, reader: &Reader, food: &Value) -> Outcome {
    let page = app.page();
    open_row(app, VET).await?;
    house.model.fail(Some(503));
    app.expect_refusal("/suggestion", 503);
    page.click("#tx-suggest").await?;
    page.wait(
        &format!("{LINE}?.textContent.trim() === 'The model could not be reached' && {LINE}.classList.contains('warn')"),
        "the line says the model could not be reached",
    )
    .await?;
    page.wait(
        "document.querySelector('#tx-category')?.textContent.trim() !== 'Food' && !document.querySelector('.fld.sugfld.on') && !document.querySelector('#tx-suggest').disabled",
        "the field is as it was and the model can be asked again",
    )
    .await?;
    page.evaluate(&format!("{LINE}.scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("suggest-failed").await?;
    house.model.fail(None);
    page.press("Cancel").await?;
    no_sheet(app).await?;
    stored(reader, &food["id"], 1, "after the refusal").await
}

/// Two rows are selected and asked about together: a sheet lists what the model proposes
/// with both ticked, Apply files them in one go, and the toast's Undo puts them back.
async fn review_two_selected(
    app: &App,
    house: &Household,
    reader: &Reader,
    food: &Value,
) -> Outcome {
    let page = app.page();
    let reply = json!({"category": food["id"], "confidence": 40, "reason": "Could be"});
    house.model.reply("category_choice", reply);
    let start = if app.is_phone() {
        "new PointerEvent('pointerdown', { bubbles: true, pointerType: 'touch' })"
    } else {
        "new MouseEvent('click', { bubbles: true, ctrlKey: true })"
    };
    page.evaluate(&format!("{}.dispatchEvent({start})", row(VET)))
        .await?;
    page.wait(
        "document.querySelector('#sel-count')?.textContent.trim() === '1 selected'",
        "the first row is selected and the bar shows",
    )
    .await?;
    // A tap as a finger makes it: down, up, then the click.
    page.evaluate(&format!(
        "(() => {{ const r = {}; for (const kind of ['pointerdown', 'pointerup']) r.dispatchEvent(new PointerEvent(kind, {{ bubbles: true, pointerType: 'touch' }})); r.click(); }})()",
        row(CAFE)
    ))
    .await?;
    page.wait(
        "document.querySelector('#sel-count')?.textContent.trim() === '2 selected'",
        "two rows are selected",
    )
    .await?;
    page.click("#sel-suggest").await?;
    let offered =
        "[...document.querySelectorAll('.sheet[aria-label=\"Suggested categories\"] .sugrow')]";
    page.wait(
        &format!("{offered}.length === 2 && {offered}.every(r => r.getAttribute('aria-pressed') === 'true' && r.querySelector('.c').textContent.includes('Food') && r.querySelector('.tag')?.textContent.trim() === 'not sure')"),
        "both rows are offered Food, ticked, and the model is not sure",
    )
    .await?;
    page.wait(
        &format!("['{VET}', '{CAFE}'].every(p => {offered}.some(r => r.textContent.includes(p))) && document.querySelector('#sug-apply button')?.textContent.trim() === 'Apply 2'"),
        "each row names its payee and Apply counts the two",
    )
    .await?;
    stored(reader, &food["id"], 1, "before the apply").await?;
    app.fits("suggest-offered").await?;
    page.press("Apply 2").await?;
    toast(app, "Categorized 2").await?;
    no_sheet(app).await?;
    page.wait(
        "document.querySelector('#sel-count')?.textContent.trim() === 'Select rows' && [...document.querySelectorAll('main#content button.tx .c')].every(c => c.textContent.trim() === 'Food')",
        "every row is filed under Food and nothing stays selected",
    )
    .await?;
    stored(reader, &food["id"], 3, "after the apply").await?;
    page.press("Undo").await?;
    toast(app, "Put back 2").await?;
    stored(reader, &food["id"], 1, "after the undo").await?;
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
        let food = begin(&app, &reader, &session).await?;
        fill_from_the_sheet(&app, &house, &reader, &food).await?;
        model_down(&app, &house, &reader, &food).await?;
        review_two_selected(&app, &house, &reader, &food).await
    }
    .await;
    app.finish(told).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_suggest_sheet_refusal_and_review_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_suggest_sheet_refusal_and_review_on_a_desktop() {
    run(DESKTOP).await;
}
