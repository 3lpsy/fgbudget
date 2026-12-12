//! The changes a household makes less often, at a phone's and a desktop's width: a split
//! transaction, a hold for next month, deleting a category, editing and closing an account,
//! merging payees and switching budgets. Each runs against the fixture backend, which a fresh
//! page load resets, so every journey stays on the document it opened.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

async fn pad(app: &App, keys: &[&str]) -> Outcome {
    for key in keys {
        app.page().evaluate(&format!("[...document.querySelectorAll('.pad button')].find(b => b.textContent.trim() === '{key}').click()")).await?;
    }
    Ok(())
}

/// 60.00 at a market, split 40 to Groceries and 20 to Household, lands as one split row.
async fn split(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    page.press("Add transaction").await?;
    page.wait("document.querySelector('.sheet .pad')", "the number pad")
        .await?;
    pad(app, &["6", "0"]).await?;
    page.edit("#tx-payee", "Corner Greengrocer").await?;
    app.pick("#tx-category", "groc", "Groceries").await?;
    page.press("Split").await?;
    page.wait(
        "document.querySelector('#split-status')?.textContent === 'Adds up'",
        "the first part holds it all",
    )
    .await?;
    page.edit("#split-amount-0", "40").await?;
    page.see("20.00 left to place").await?;
    app.pick("#split-category-1", "hou", "Household").await?;
    page.edit("#split-amount-1", "20").await?;
    page.wait(
        "document.querySelector('#split-status')?.textContent === 'Adds up'",
        "the parts add up",
    )
    .await?;
    app.fits("split").await?;
    page.press("Add").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.see("Split in 2: Groceries, Household").await
}

/// $300 of November's $420 is held for December, then given back.
async fn hold(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.click("#to-budget").await?;
    page.edit("#hold-amount", "300").await?;
    app.fits("hold").await?;
    page.press("Hold for next month").await?;
    page.wait(
        "document.querySelector('#to-budget')?.textContent === '$120'",
        "to budget drops by the hold",
    )
    .await?;
    page.see("Holding 300 for December").await?;
    page.click("#to-budget").await?;
    page.see("Held for next month").await?;
    page.press("Reset hold").await?;
    page.wait(
        "document.querySelector('#to-budget')?.textContent === '$420'",
        "to budget is whole again",
    )
    .await
}

/// Dining out is deleted and its transactions move to Groceries. Same document as `hold`.
async fn delete_category(app: &App) -> Outcome {
    let page = app.page();
    page.wait("!document.querySelector('.sheet')", "no sheet is open")
        .await?;
    page.press("Dining out").await?;
    page.press("Edit category").await?;
    page.press("Delete or merge category").await?;
    app.pick("#remove-move-to", "groc", "Groceries").await?;
    app.fits("delete-category").await?;
    page.press("Merge into Groceries").await?;
    page.see("Merged Dining out into Groceries").await?;
    page.wait(
        "![...document.querySelectorAll('.tr .name')].some(e => e.textContent.trim() === 'Dining out')",
        "the category leaves the table",
    )
    .await
}

/// The car loan is renamed, closed with its balance moved to Checking, and reopened.
async fn accounts(app: &App) -> Outcome {
    let page = app.page();
    app.open("/accounts").await?;
    page.press("Edit Car loan").await?;
    page.edit("#edit-account-name", "Hatchback loan").await?;
    app.fits("account-edit").await?;
    page.press("Save").await?;
    page.see("Hatchback loan").await?;
    page.press("Edit Hatchback loan").await?;
    page.press("Close this account\u{2026}").await?;
    app.choose_named("#close-transfer", "Checking").await?;
    app.fits("account-close").await?;
    page.press("Close account").await?;
    page.see("Closed Hatchback loan").await?;
    page.press("Reopen Hatchback loan").await?;
    page.see("Reopened Hatchback loan").await?;
    page.press("Edit Hatchback loan").await
}

/// A second spelling of a market is folded into the first.
async fn payees(app: &App) -> Outcome {
    let page = app.page();
    app.open("/payees").await?;
    page.press("New payee").await?;
    page.edit("#payee-name", "Fernhill Mkt").await?;
    page.press("Add payee").await?;
    page.see("Added Fernhill Mkt").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.evaluate("[...document.querySelectorAll('button.rw')].find(b => b.querySelector('.p')?.textContent === 'Fernhill Mkt').click()").await?;
    app.pick("#merge-into", "fern", "Fernhill Market").await?;
    app.fits("payee-merge").await?;
    page.press("Merge").await?;
    page.see("Merged Fernhill Mkt into Fernhill Market").await?;
    page.wait(
        "![...document.querySelectorAll('button.rw .p')].some(e => e.textContent === 'Fernhill Mkt')",
        "the merged payee leaves the list",
    )
    .await
}

/// The second budget is opened and is empty; a third is made and opened.
async fn budgets(app: &App) -> Outcome {
    let page = app.page();
    let switcher = if app.is_phone() {
        app.open("/more").await?;
        "main .bsw"
    } else {
        app.open("/").await?;
        ".side .bsw"
    };
    page.click(switcher).await?;
    page.see("New budget").await?;
    app.fits("budgets").await?;
    page.press("Cabin").await?;
    page.see("Opened Cabin").await?;
    page.wait(
        &format!("document.querySelector('{switcher} #budget-name')?.textContent === 'Cabin'"),
        "the switcher names the open budget",
    )
    .await?;
    page.press("Budget").await?;
    page.see("Set up your budget").await?;
    if app.is_phone() {
        // By its address: the tab's text also carries the unread badge.
        page.click(".tabs a[href='/more']").await?;
    }
    page.click(switcher).await?;
    page.edit("#new-budget", "Lake house").await?;
    page.press("Create budget").await?;
    page.see("Opened Lake house").await
}

/// A sign-in that may only read sees the month, is told so, and is offered nothing to change.
async fn reader(app: &App) -> Outcome {
    let page = app.page();
    page.load("/?as=reader", "document.querySelector('#to-budget')")
        .await?;
    page.wait(
        "document.querySelector('.top .ro')?.textContent.trim() === 'Read only'",
        "the read-only notice",
    )
    .await?;
    app.fits("read-only").await?;
    let offered = page.text("[...document.querySelectorAll('button')].filter(b => ['Add transaction', 'Assign', 'Add group'].includes(b.getAttribute('aria-label') ?? b.textContent.trim())).length + ''").await?;
    fgbudget_e2e::same(offered, "0".into(), "write controls offered to a reader")?;
    page.press("Groceries").await?;
    page.press("View category").await?;
    page.wait("location.pathname === '/categories/cat-groceries' && document.querySelector('.cat-ledger .tx')", "reader's category transactions").await?;
    page.click(".cat-ledger .tx").await?;
    page.see("Transaction details").await?;
    page.wait(r#"!document.querySelector('.cat-actions,.sheet input,.sheet textarea') && document.querySelector('.sheet a[href^="/accounts/"]')"#, "readable details with an account link").await?;
    page.press("Done").await
}

/// Someone with no budget names the first one and lands on its empty month.
async fn newcomer(app: &App) -> Outcome {
    let page = app.page();
    page.load(
        "/?as=newcomer",
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    app.fits("first-budget").await?;
    page.edit("#first-budget", "Our home").await?;
    page.press("Create budget").await?;
    page.wait(
        "document.querySelector('.app #to-budget')",
        "the new budget's month",
    )
    .await?;
    page.see("Set up your budget").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        split(&app).await?;
        hold(&app).await?;
        delete_category(&app).await?;
        accounts(&app).await?;
        payees(&app).await?;
        budgets(&app).await?;
        reader(&app).await?;
        newcomer(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_rarer_changes_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_rarer_changes_on_a_desktop() {
    run(DESKTOP).await;
}
