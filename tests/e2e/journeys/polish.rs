//! How the app behaves around its edges, at a phone's and a desktop's width: a refused write
//! keeps the form and what was typed, a sheet holds the keyboard and hands it back, a
//! message never lies over a row, and a household with thousands of rows still fits and pages.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};
use serde_json::json;

/// A name the server refuses for its length.
const TOO_LONG: &str = "Dining out, takeaways, the cafe by the station, the bakery on Saturdays and every other meal nobody cooked";

async fn tab(app: &App, is_backward: bool) -> Outcome {
    for kind in ["rawKeyDown", "keyUp"] {
        app.page()
            .cdp(
                "Input.dispatchKeyEvent",
                json!({ "type": kind, "key": "Tab", "code": "Tab", "windowsVirtualKeyCode": 9,
                    "modifiers": if is_backward { 8 } else { 0 } }),
            )
            .await?;
    }
    Ok(())
}

/// The server refuses a rename: the sheet stays, says why beside the field and keeps the text.
async fn refusal_keeps_the_form(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.press("Dining out").await?;
    page.press("Edit category").await?;
    page.edit("#cat-name", TOO_LONG).await?;
    page.press("Save").await?;
    page.wait(
        "document.querySelector('.sheet [role=alert]')?.textContent.includes('100 characters')",
        "the refusal shows in the sheet",
    )
    .await?;
    page.wait(
        &format!(
            "document.querySelector('#cat-name')?.value === {} && !document.querySelector('.toast')",
            json!(TOO_LONG)
        ),
        "what was typed is kept and nothing claims success",
    )
    .await?;
    app.fits("refused-rename").await?;
    page.edit("#cat-name", "Eating out").await?;
    page.wait(
        "!document.querySelector('.sheet [role=alert]')",
        "editing clears the refusal",
    )
    .await?;
    page.press("Save").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.see("Eating out").await
}

/// Tab stays inside an open sheet in both directions; Escape closes it and focus goes back to
/// what opened it. Same document as the rename.
async fn a_sheet_holds_the_keyboard(app: &App) -> Outcome {
    let page = app.page();
    let opener =
        "[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Eating out')";
    page.wait(
        &format!("(() => {{ const b = {opener}; if (!b) return false; b.focus(); b.click(); return true; }})()"),
        "open the category from the keyboard's place",
    )
    .await?;
    page.wait("document.querySelector('.sheet .trio')", "the sheet opens")
        .await?;
    for step in 0..24 {
        tab(app, step >= 16).await?;
        page.wait(
            "!!document.activeElement?.closest('.sheet')",
            "focus stays in the sheet",
        )
        .await?;
    }
    page.cdp(
        "Input.dispatchKeyEvent",
        json!({ "type": "rawKeyDown", "key": "Escape", "code": "Escape", "windowsVirtualKeyCode": 27 }),
    )
    .await?;
    page.wait(
        "!document.querySelector('.sheet')",
        "Escape closes the sheet",
    )
    .await?;
    page.wait(
        &format!("document.activeElement === {opener}"),
        "focus returns to the row that opened the sheet",
    )
    .await
}

/// A transaction is added and its message shows without touching any row of the list.
async fn a_message_covers_no_row(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    page.press("Add transaction").await?;
    page.wait("document.querySelector('.sheet .pad')", "the number pad")
        .await?;
    page.evaluate("[...document.querySelectorAll('.pad button')].find(b => b.textContent.trim() === '7').click()")
        .await?;
    page.press("Add").await?;
    page.wait(
        "(() => { const t = document.querySelector('.toast')?.getBoundingClientRect(); if (!t || document.querySelector('.sheet')) return false;
            return [...document.querySelectorAll('.tx, .day')].every(r => { const b = r.getBoundingClientRect(); return b.top >= t.bottom || b.bottom <= t.top; }); })()",
        "the message lies clear of every row",
    )
    .await?;
    app.fits("message-clear-of-rows").await
}

/// 5,000 transactions and 200 categories: the list shows its newest 50 and grows as its end is
/// reached, and long names and wide amounts stay inside the page.
async fn a_large_household_pages(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions?as=large").await?;
    page.see("The newest 50").await?;
    page.wait(
        "document.querySelectorAll('.tx').length === 50",
        "fifty rows, not five thousand",
    )
    .await?;
    app.fits("transactions-large").await?;
    page.evaluate("document.querySelector('#tx-count').scrollIntoView()")
        .await?;
    // A step that lands with the end still in sight asks again, so 100 is a floor.
    page.wait(
        "document.querySelectorAll('.tx').length >= 100",
        "reaching the end adds a step",
    )
    .await?;
    app.fits("transactions-grown").await?;
    app.open("/?as=large").await?;
    page.see("Category 20.10").await?;
    app.fits("budget-large").await
}

/// Keyboard pagination keeps the same focused button across successive batches.
async fn pagination_keeps_focus(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions?as=large").await?;
    page.see("The newest 50").await?;
    page.focus("Show more").await?;
    for count in [100, 150] {
        page.press_enter().await?;
        page.wait(
            &format!("document.querySelectorAll('.tx').length === {count}"),
            "Enter loads another batch",
        )
        .await?;
        page.wait(
            "window.__focused.isConnected && document.activeElement === window.__focused",
            "the pagination button keeps keyboard focus",
        )
        .await?;
    }
    Ok(())
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        refusal_keeps_the_form(&app).await?;
        a_sheet_holds_the_keyboard(&app).await?;
        a_message_covers_no_row(&app).await?;
        a_large_household_pages(&app).await?;
        pagination_keeps_focus(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_edges_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_edges_on_a_desktop() {
    run(DESKTOP).await;
}
