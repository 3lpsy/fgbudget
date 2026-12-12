//! Recurring items at a phone's and a desktop's width, on the fixture's seven items and three
//! suggestions: the summary and what falls due, search and the status filter, two suggestions
//! confirmed and undone and one dismissed, an item added, edited, paused, resumed and deleted,
//! a category budgeting its bills, a transaction made recurring, the page on a server with
//! recurring items off, and a household that pages.
//! One document for the writes, since a page load resets the fixture.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

const ITEMS: &str = "document.querySelectorAll('a.rr').length";
const SUGGESTIONS: &str = "document.querySelectorAll('.rsg').length";
const DUES: &str = "document.querySelectorAll('a.rdue').length";
const SHEET_BUTTON: &str = ".sheet .foot button";

/// Waits until the first match of `selector` reads exactly `text`.
async fn reads(app: &App, selector: &str, text: &str) -> Outcome {
    let (found, wanted) = (serde_json::json!(selector), serde_json::json!(text));
    app.page()
        .wait(
            &format!("document.querySelector({found})?.textContent.trim() === {wanted}"),
            &format!("{selector} reads {text:?}"),
        )
        .await
}

async fn count(app: &App, what: &str, wanted: usize, label: &str) -> Outcome {
    app.page()
        .wait(&format!("{what} === {wanted}"), label)
        .await
}

async fn toast(app: &App, text: &str, has_undo: bool) -> Outcome {
    let undo = if has_undo {
        " && e.querySelector('.act')?.textContent === 'Undo'"
    } else {
        ""
    };
    app.page()
        .wait(
            &format!("[...document.querySelectorAll('.toast')].some(e => e.textContent.includes('{text}'){undo})"),
            &format!("the toast says {text:?}"),
        )
        .await
}

/// Opens an item from the list by its name.
async fn open_item(app: &App, name: &str) -> Outcome {
    let script = format!(
        "(() => {{ const row = [...document.querySelectorAll('a.rr')].find(e => e.querySelector('.name')?.textContent === '{name}'); if (!row) return false; row.click(); return true; }})()"
    );
    app.page().wait(&script, &format!("open {name}")).await?;
    reads(app, "#rec-name", name).await
}

/// Through the sidebar on a desktop, through More on a phone: listed, since the server tracks them.
async fn reach(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    if app.is_phone() {
        page.click(".tabs a[href='/more']").await?;
        page.click(".more a[href='/recurring']").await?;
    } else {
        page.click(".side .nav a[href='/recurring']").await?;
    }
    page.wait("document.querySelector('#rec-monthly')", "the summary")
        .await
}

/// The summary counts what needs a look; the overdue pharmacy bill leads what falls due.
async fn the_summary_and_what_falls_due(app: &App) -> Outcome {
    let page = app.page();
    reads(app, "#rec-flagged", "2").await?;
    page.wait(
        "document.querySelector('.rdue .p')?.textContent === 'Tidewater Pharmacy' && document.querySelector('.rdue .c')?.textContent.includes('Missed')",
        "the missed bill comes first",
    )
    .await?;
    count(app, ITEMS, 7, "seven items").await?;
    reads(app, "#rec-count", "7 items").await?;
    count(app, SUGGESTIONS, 3, "three suggestions").await?;
    app.fits("recurring").await
}

/// The search and the status filter are answered by the server.
async fn the_list_narrows(app: &App) -> Outcome {
    let page = app.page();
    page.edit("#rec-search", "lumen").await?;
    count(app, ITEMS, 1, "one item holds lumen").await?;
    reads(app, "#rec-count", "1 item").await?;
    app.fits("recurring-search").await?;
    page.edit("#rec-search", "").await?;
    count(app, ITEMS, 7, "all seven again").await?;
    page.choose("#rec-status", "paused").await?;
    count(app, ITEMS, 1, "one paused item").await?;
    page.see("Gym membership").await?;
    page.choose("#rec-status", "").await?;
    count(app, ITEMS, 7, "every status again").await
}

/// Ticks a suggestion by its payee.
async fn tick(app: &App, payee: &str) -> Outcome {
    app.page()
        .click(&format!(".rsg[aria-label='{payee}'] .rck"))
        .await
}

/// Two ticked are confirmed after the sheet lists them, and undone from the toast; one more
/// is dismissed. Edit opens one as a new item to adjust.
async fn suggestions_are_decided(app: &App) -> Outcome {
    let page = app.page();
    page.press("Edit Greenway Co-op").await?;
    page.wait(
        "document.querySelector('#rf-name')?.value === 'Greenway Co-op' && document.querySelector('#rf-amount')?.value === '46.00'",
        "the add sheet holds the suggestion",
    )
    .await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    tick(app, "Greenway Co-op").await?;
    tick(app, "Northwind Fuel").await?;
    page.press("Confirm 2").await?;
    let rows = "document.querySelectorAll('.sheet .pick.confirm .rw')";
    page.wait(
        &format!("{rows}.length === 2 && document.querySelector('{SHEET_BUTTON}')?.textContent.trim() === 'Confirm 2'"),
        "the sheet lists both",
    )
    .await?;
    app.fits("recurring-confirm").await?;
    page.click(SHEET_BUTTON).await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    toast(app, "Confirmed 2", true).await?;
    count(app, SUGGESTIONS, 1, "one suggestion waits").await?;
    count(app, ITEMS, 9, "two items made").await?;
    page.press("Undo").await?;
    toast(app, "Undone", false).await?;
    count(app, SUGGESTIONS, 3, "both wait again").await?;
    count(app, ITEMS, 7, "the two items are gone").await?;
    tick(app, "Harbor Hardware").await?;
    page.press("Dismiss 1").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Dismissed 1", true).await?;
    count(app, SUGGESTIONS, 2, "two suggestions wait").await
}

/// A refusal keeps the sheet and says why; filled in, the item is added and opens.
async fn an_item_is_added(app: &App) -> Outcome {
    let page = app.page();
    page.wait(
        "(() => { const b = [...document.querySelectorAll('.tb-a button')].find(b => b.textContent.trim() === 'Add'); if (!b) return false; b.click(); return true; })()",
        "press Add",
    )
    .await?;
    page.edit("#rf-name", "Water bill").await?;
    page.click(SHEET_BUTTON).await?;
    page.wait(
        "document.querySelector('.sheet .hint.warn') && document.querySelector('#rf-name')?.value === 'Water bill'",
        "the sheet says what is missing and keeps the name",
    )
    .await?;
    app.pick("#rf-payee", "Tidewater", "Tidewater Pharmacy")
        .await?;
    app.choose_named("#rf-account", "Checking").await?;
    page.edit("#rf-amount", "45.00").await?;
    page.press("Varies").await?;
    page.wait(
        "document.querySelector('#rf-low')?.value === '45.00' && document.querySelector('#rf-high')?.value === '45.00'",
        "the range starts from the amount",
    )
    .await?;
    app.fits("recurring-add").await?;
    page.press("Varies").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Added Water bill", false).await?;
    count(app, ITEMS, 8, "eight items").await?;
    open_item(app, "Water bill").await?;
    reads(app, "#item-expected", "\u{2212}45.00").await?;
    page.press("All recurring").await?;
    page.wait("document.querySelector('#rec-monthly')", "back on the list")
        .await
}

/// The pencil edits the range; the menu pauses and resumes.
async fn an_item_is_edited_and_paused(app: &App) -> Outcome {
    let page = app.page();
    open_item(app, "Brightline Energy").await?;
    page.wait("document.querySelector('.rpc')", "its price change")
        .await?;
    app.fits("recurring-item").await?;
    page.press("Edit Brightline Energy").await?;
    page.wait(
        "document.querySelector('#rf-high')?.value === '126.00'",
        "the range's far end",
    )
    .await?;
    app.fits("recurring-edit").await?;
    page.edit("#rf-high", "130.00").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Saved", false).await?;
    reads(app, "#item-expected", "\u{2212}98.00 to \u{2212}130.00").await?;
    page.press("More for Brightline Energy").await?;
    page.wait("document.querySelector('.rmenu')", "the menu")
        .await?;
    app.fits("recurring-menu").await?;
    page.press("Pause").await?;
    reads(app, "#rec-status", "Paused").await?;
    page.press("More for Brightline Energy").await?;
    page.press("Resume").await?;
    reads(app, "#rec-status", "Active").await?;
    page.press("All recurring").await?;
    page.wait("document.querySelector('#rec-monthly')", "back on the list")
        .await
}

/// Delete asks first, then leaves for the list, where the item is gone.
async fn an_item_is_deleted(app: &App) -> Outcome {
    let page = app.page();
    open_item(app, "Gym membership").await?;
    page.press("More for Gym membership").await?;
    page.press("Delete").await?;
    page.wait(
        "document.querySelector('.sheet')?.textContent.includes('Delete Gym membership?')",
        "the question",
    )
    .await?;
    app.fits("recurring-delete").await?;
    page.click(".sheet .foot .btn.dan").await?;
    toast(app, "Deleted Gym membership", false).await?;
    page.wait("document.querySelector('#rec-monthly')", "back on the list")
        .await?;
    count(app, ITEMS, 7, "seven items again").await?;
    page.wait(
        "![...document.querySelectorAll('a.rr .name')].some(e => e.textContent === 'Gym membership')",
        "the gym is gone",
    )
    .await
}

/// December has nothing budgeted yet: Subscriptions shows Lumen due and "Budget it" gives it
/// the bill's amount.
async fn a_category_budgets_its_bills(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.press("Next month").await?;
    page.wait(
        "document.querySelector('#month')?.textContent === 'December 2026'",
        "December",
    )
    .await?;
    page.press("Subscriptions").await?;
    page.wait(
        "document.querySelector('.sheet .rcm .rw .p')?.textContent === 'Lumen Streaming'",
        "the bill that falls due",
    )
    .await?;
    app.fits("recurring-category").await?;
    page.press("Budget it").await?;
    toast(app, "Budgeted 15.00", false).await?;
    page.wait(
        "![...document.querySelectorAll('.sheet .rcm button')].some(b => b.textContent.trim() === 'Budget it')",
        "nothing left to budget",
    )
    .await
}

/// A bill paid once becomes a recurring item from its sheet; its row is marked and its sheet
/// then leads to the item.
async fn a_transaction_becomes_recurring(app: &App) -> Outcome {
    let page = app.page();
    let row = "[...document.querySelectorAll('main#content button.tx')].find(r => r.querySelector('.p')?.textContent.trim() === 'Fiberloop')";
    app.open("/transactions").await?;
    page.wait(
        &format!("(() => {{ const r = {row}; if (!r) return false; r.click(); return true; }})()"),
        "open Fiberloop",
    )
    .await?;
    page.press("Make recurring").await?;
    page.choose("#make-recurring-cadence", "monthly").await?;
    app.fits("recurring-make").await?;
    page.press("Add to Recurring").await?;
    toast(app, "Fiberloop is recurring", false).await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.wait(
        &format!("{row}?.querySelector('.tag')?.textContent === 'Recurring'"),
        "the row is marked",
    )
    .await?;
    page.wait(
        &format!("(() => {{ const r = {row}; if (!r) return false; r.click(); return true; }})()"),
        "open Fiberloop again",
    )
    .await?;
    page.press("Recurring item").await?;
    reads(app, "#rec-name", "Fiberloop").await
}

/// With recurring items off the navigation leaves them out and the page says so plainly.
async fn off_on_a_basic_server(app: &App) -> Outcome {
    let page = app.page();
    app.open("/recurring?as=basic").await?;
    page.wait("document.querySelector('#recurring-off')", "the off note")
        .await?;
    app.fits("recurring-off").await?;
    if app.is_phone() {
        app.open("/more?as=basic").await?;
        page.see("Settings").await?;
    }
    page.wait(
        "!document.querySelector(\".side .nav a[href='/recurring'], .more a[href='/recurring']\")",
        "no way to recurring items",
    )
    .await
}

/// Fifty items first; reaching the end lists the rest.
async fn a_large_household_pages(app: &App) -> Outcome {
    let page = app.page();
    app.open("/recurring?as=large").await?;
    reads(app, "#rec-count", "The first 50").await?;
    count(app, ITEMS, 50, "fifty items").await?;
    reads(app, "#rec-suggestion-count", "43 suggestions").await?;
    // A month of dates shows its first six until the rest are asked for.
    count(app, DUES, 6, "six dates").await?;
    app.fits("recurring-large").await?;
    page.wait(
        "(() => { const b = [...document.querySelectorAll('.count button')].find(b => b.textContent.startsWith('Show all')); if (!b) return false; b.click(); return true; })()",
        "press Show all",
    )
    .await?;
    page.wait(&format!("{DUES} > 6"), "every date").await?;
    page.press("Show fewer").await?;
    count(app, DUES, 6, "six again").await?;
    page.evaluate("document.querySelector('#rec-count').scrollIntoView()")
        .await?;
    reads(app, "#rec-count", "67 items").await?;
    app.fits("recurring-large-all").await
}

async fn schedule_averages(app: &App) -> Outcome {
    let page = app.page();
    app.open("/recurring?as=reader").await?;
    page.press("Breakdown").await?;
    page.wait(
        "document.querySelector('.rec-rate-totals dd') && document.querySelector('.rec-rate-list')",
        "active schedule equivalents",
    )
    .await?;
    page.press("Yearly").await?;
    page.wait("document.querySelector('[aria-label=\"Average period\"] button[aria-checked=true]')?.textContent === 'Yearly'","choose yearly").await?;
    let yearly = app.text_of(".rec-rate-totals dd").await?;
    page.press("Weekly").await?;
    page.wait(
        &format!(
            "document.querySelector('.rec-rate-totals dd')?.textContent !== '{}'",
            yearly
        ),
        "weekly expenses use the weekly equivalent",
    )
    .await?;
    app.fits("recurring-breakdown-weekly").await?;
    page.press("Monthly").await?;
    page.see("Average income").await?;
    page.press("Close").await?;
    page.wait(
        "!document.querySelector('.sheet')",
        "back to upcoming due dates",
    )
    .await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        reach(&app).await?;
        the_summary_and_what_falls_due(&app).await?;
        the_list_narrows(&app).await?;
        suggestions_are_decided(&app).await?;
        an_item_is_added(&app).await?;
        an_item_is_edited_and_paused(&app).await?;
        an_item_is_deleted(&app).await?;
        a_category_budgets_its_bills(&app).await?;
        a_transaction_becomes_recurring(&app).await?;
        off_on_a_basic_server(&app).await?;
        a_large_household_pages(&app).await?;
        schedule_averages(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn recurring_items_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn recurring_items_on_a_desktop() {
    run(DESKTOP).await;
}
