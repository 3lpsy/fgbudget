//! The proposals that wait for approval, at a phone's and a desktop's width, on the fixture's
//! seven: approve and undo, reject, a preview the budget has moved under, one that fails,
//! and two decided at once, in one document, since a page load resets the fixture. A load
//! then starts it again for three decided at once, one of which fails.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

const OPTION: &str = "document.querySelector('[data-kind=Proposals]')";
const CARDS: &str = "document.querySelectorAll('article.item.prop')";
const BADGE: &str = "document.querySelector('nav [aria-current=page] em')?.textContent";

const GROCERIES: &str = "Set category to Groceries on 2 transactions";
const DINING: &str = "Change what Dining out is budgeted in November 2026";
const RULE: &str = "Add a rule";
const RETIRED: &str = "Delete a rule";
const GARDEN: &str = "Add a transaction to Checking";
const PETS: &str = "Rename a category";
const TRAVEL: &str = "Set category to Travel on 5 transactions";

fn card(summary: &str) -> String {
    format!("document.querySelector('article.item.prop[aria-label=\"Proposal: {summary}\"]')")
}

/// Presses a button of one proposal's card.
async fn answer(app: &App, summary: &str, label: &str) -> Outcome {
    let script = format!(
        "(() => {{ const b = [...({}?.querySelectorAll('.acts button') ?? [])].find(b => b.textContent.trim() === '{label}' && !b.disabled && b.getAttribute('aria-disabled') !== 'true'); if (!b) return false; b.click(); return true; }})()",
        card(summary)
    );
    app.page()
        .wait(&script, &format!("{label} on {summary:?}"))
        .await
}

/// Failed cards stay visible but do not inflate the pending count.
async fn waiting(app: &App, count: usize) -> Outcome {
    app.page()
        .evaluate("document.querySelector('#inbox-types').click()")
        .await?;
    app.page()
        .wait(
            &format!("{OPTION}?.querySelector('.n')?.textContent === '{count}'"),
            &format!("the dropdown counts {count}"),
        )
        .await?;
    app.page()
        .evaluate("document.querySelector('.inbox-filter-dismiss').click()")
        .await?;
    Ok(())
}

async fn proposals_only(app: &App) -> Outcome {
    let page = app.page();
    page.evaluate("document.querySelector('#inbox-types').click()")
        .await?;
    page.wait(
        "document.querySelector('.inbox-type-all input')",
        "type choices",
    )
    .await?;
    page.evaluate("document.querySelector('.inbox-type-all input').click()")
        .await?;
    page.wait(
        "document.querySelector('#inbox-types').textContent.trim() === 'None'",
        "no types selected",
    )
    .await?;
    page.evaluate(&format!("{OPTION}.querySelector('input').click()"))
        .await?;
    page.wait(
        "document.querySelector('#inbox-types').textContent.trim() === 'Proposals'",
        "proposals selected",
    )
    .await?;
    page.evaluate("document.querySelector('.inbox-filter-dismiss').click()")
        .await?;
    Ok(())
}

async fn types_and_sorting(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox").await?;
    page.wait(
        "document.querySelectorAll('article.item').length === 14",
        "all kinds together",
    )
    .await?;
    page.click("#inbox-types").await?;
    page.click(".inbox-type-all input").await?;
    page.see("No matching items").await?;
    page.click("[data-kind=Categorize] input").await?;
    page.click("[data-kind=Receipts] input").await?;
    page.wait("document.querySelectorAll('article.item').length === 6 && !document.querySelector('article.prop')", "two types together").await?;
    app.fits("inbox-types-open").await?;
    page.evaluate("document.querySelector('.inbox-type-options').dispatchEvent(new KeyboardEvent('keydown', {key:'Escape', bubbles:true}))").await?;
    page.wait("!document.querySelector('.inbox-type-options') && document.activeElement.id === 'inbox-types'", "Escape restores focus").await?;
    for sort in ["Amount", "Type", "Date", "Name"] {
        page.choose("#inbox-sort", sort).await?;
        page.wait(
            &format!("document.querySelector('#inbox-sort').value === '{sort}'"),
            "chosen ordering",
        )
        .await?;
    }
    page.choose("#inbox-sort", "Amount").await?;
    page.wait("document.querySelector('#inbox-sort-order').getAttribute('aria-label').includes('Descending')", "descending first").await?;
    page.click("#inbox-sort-order").await?;
    page.wait("document.querySelector('#inbox-sort-order').getAttribute('aria-label').includes('Ascending')", "direction toggled").await?;
    app.fits("inbox-sorted").await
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

async fn the_dropdown_lists_what_waits(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox").await?;
    waiting(app, 7).await?;
    // The navigation counts them with the inbox's seven.
    page.wait(
        &format!("{BADGE}.startsWith('14')"),
        "the badge counts both",
    )
    .await?;
    app.fits("proposals-dropdown").await?;
    proposals_only(app).await?;
    page.wait(&format!("{CARDS}.length === 7"), "seven proposals")
        .await?;
    let first = card(GROCERIES);
    page.wait(
        &format!("['Assistant, for Sam', 'These look like groceries.', 'Category', 'Groceries', 'A transfer, left as it is', 'No longer there'].every(text => {first}?.textContent.includes(text))"),
        "who proposed it, the note, the rows and why two are skipped",
    )
    .await?;
    page.wait(
        &format!("{first}.querySelectorAll('.pr').length === 4 && {first}.querySelectorAll('.pr.skip').length === 2"),
        "four rows, two of them set back",
    )
    .await?;
    page.wait(
        &format!("{}?.textContent.includes('and 2 more')", card(TRAVEL)),
        "the rows a preview does not keep are counted",
    )
    .await?;
    // A table from 900px, grouped rows under it.
    let header = if app.is_phone() { "none" } else { "grid" };
    page.wait(
        &format!("getComputedStyle(document.querySelector('.prh')).display === '{header}'"),
        "the rows' header suits the width",
    )
    .await?;
    page.wait(
        &format!("[...{first}.querySelectorAll('.acts button')].every(b => b.getBoundingClientRect().height >= {})", if app.is_phone() { 44 } else { 34 }),
        "the answers are tall enough to press",
    )
    .await?;
    app.fits("proposals-list").await
}

/// Approve applies the change and the card leaves; the toast's Undo takes the change back.
async fn approve_and_undo(app: &App) -> Outcome {
    let page = app.page();
    answer(app, GROCERIES, "Approve").await?;
    toast(app, "Approved", true).await?;
    page.wait(&format!("!{}", card(GROCERIES)), "the card leaves")
        .await?;
    waiting(app, 6).await?;
    page.wait(&format!("!{BADGE}.startsWith('14')"), "the badge follows")
        .await?;
    app.fits("proposals-approved").await?;
    page.press("Undo").await?;
    toast(app, "Undone", false).await?;
    page.wait(
        "!document.querySelector('.toast .act')",
        "the undo is spent",
    )
    .await?;
    app.fits("proposals-undone").await
}

async fn reject_one(app: &App) -> Outcome {
    answer(app, RULE, "Reject").await?;
    toast(app, "Rejected", false).await?;
    app.page()
        .wait(&format!("!{}", card(RULE)), "the card leaves")
        .await?;
    waiting(app, 5).await?;
    app.fits("proposals-rejected").await
}

/// The budget moved under this one: the first approval changes nothing, and the card shows
/// what it would change now and says so. The second applies it.
async fn approve_a_stale_one(app: &App) -> Outcome {
    let page = app.page();
    let dining = card(DINING);
    page.wait(
        &format!("{dining}?.textContent.includes('240.00') && !{dining}.querySelector('.moved')"),
        "the stored preview",
    )
    .await?;
    answer(app, DINING, "Approve").await?;
    page.wait(
        &format!("{dining}?.querySelector('.moved')?.textContent === 'The budget changed. This is what it would change now.'"),
        "the card says the budget changed",
    )
    .await?;
    page.wait(
        &format!(
            "{dining}.textContent.includes('250.00') && !{dining}.textContent.includes('240.00')"
        ),
        "the preview is the new one",
    )
    .await?;
    waiting(app, 5).await?;
    page.evaluate(&format!("{dining}.scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("proposals-moved").await?;
    answer(app, DINING, "Approve").await?;
    page.wait(&format!("!{dining}"), "the card leaves").await?;
    waiting(app, 4).await
}

/// A change that can no longer be made stays on screen to say why, until dismissed.
async fn approve_one_that_fails(app: &App) -> Outcome {
    let page = app.page();
    let retired = card(RETIRED);
    answer(app, RETIRED, "Approve").await?;
    page.wait(
        &format!("{retired}?.querySelector('.kind .tag')?.textContent === 'Failed' && {retired}.querySelector('[role=alert]')?.textContent.includes('no longer there')"),
        "the card says it failed and why",
    )
    .await?;
    waiting(app, 3).await?;
    page.evaluate(&format!("{retired}.scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("proposals-failed").await?;
    answer(app, RETIRED, "Dismiss").await?;
    page.wait(&format!("!{retired}"), "the card leaves").await
}

/// Select, two cards, Approve 2: the sheet lists both with a tick and the count on its
/// button, and the toast says how many were applied.
async fn approve_two_at_once(app: &App) -> Outcome {
    let page = app.page();
    page.press("Select").await?;
    page.wait("document.querySelector('.pickbar')", "the selection bar")
        .await?;
    for summary in [GARDEN, PETS] {
        page.evaluate(&format!(
            "{}.querySelector('.pickrow').click()",
            card(summary)
        ))
        .await?;
    }
    page.wait(
        "document.querySelector('#proposal-sel-count')?.textContent.trim() === '2 proposals selected'",
        "two are selected",
    )
    .await?;
    app.fits("proposals-picked").await?;
    page.press("Approve 2").await?;
    let rows = "document.querySelectorAll('.sheet .pick.confirm .rw')";
    let button = "document.querySelector('.sheet .foot button')";
    page.wait(
        &format!("{rows}.length === 2 && [...{rows}].every(e => e.querySelector('.ck.on')) && {button}?.textContent.trim() === 'Approve 2'"),
        "both are ticked and the button counts them",
    )
    .await?;
    app.fits("proposals-confirm").await?;
    // A tick taken off leaves that one out; put back, it counts again.
    page.evaluate(&format!("{rows}[0].click()")).await?;
    page.wait(
        &format!("{button}.textContent.trim() === 'Approve 1'"),
        "one left out",
    )
    .await?;
    page.evaluate(&format!("{rows}[0].click()")).await?;
    page.wait(
        &format!("{button}.textContent.trim() === 'Approve 2'"),
        "both again",
    )
    .await?;
    page.evaluate(&format!("{button}.click()")).await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    toast(app, "Approved 2", true).await?;
    page.wait(&format!("{CARDS}.length === 1"), "one proposal is left")
        .await?;
    waiting(app, 1).await?;
    page.press("Done").await?;
    page.wait("!document.querySelector('.pickbar')", "selecting ends")
        .await?;
    app.fits("proposals-bulk-approved").await
}

async fn reject_the_last(app: &App) -> Outcome {
    answer(app, TRAVEL, "Reject").await?;
    app.page().see("No matching items").await?;
    waiting(app, 0).await?;
    app.fits("proposals-none").await
}

/// One that fails inside a bulk approval stays on screen with its reason, as it does when
/// approved alone. A load starts the fixture again, so the failing one waits once more.
async fn approve_three_with_one_that_fails(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox").await?;
    proposals_only(app).await?;
    page.wait(&format!("{CARDS}.length === 7"), "seven proposals again")
        .await?;
    page.press("Select").await?;
    for summary in [GARDEN, PETS, RETIRED] {
        page.evaluate(&format!(
            "{}.querySelector('.pickrow').click()",
            card(summary)
        ))
        .await?;
    }
    page.press("Approve 3").await?;
    page.wait(
        "document.querySelector('.sheet .foot button')?.textContent.trim() === 'Approve 3'",
        "the sheet counts three",
    )
    .await?;
    page.evaluate("document.querySelector('.sheet .foot button').click()")
        .await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    toast(app, "Approved 2, skipped 1 (1 could not be applied)", true).await?;
    let retired = card(RETIRED);
    page.wait(
        &format!("{retired}?.querySelector('.kind .tag')?.textContent === 'Failed' && {retired}.querySelector('[role=alert]')?.textContent.includes('no longer there')"),
        "the failed card stays and says why",
    )
    .await?;
    page.wait(&format!("{CARDS}.length === 5"), "four wait, one failed")
        .await?;
    waiting(app, 4).await?;
    page.press("Done").await?;
    page.evaluate(&format!("{retired}.scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("proposals-bulk-failed").await?;
    answer(app, RETIRED, "Dismiss").await?;
    page.wait(&format!("!{retired}"), "the card leaves").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        types_and_sorting(&app).await?;
        the_dropdown_lists_what_waits(&app).await?;
        approve_and_undo(&app).await?;
        reject_one(&app).await?;
        approve_a_stale_one(&app).await?;
        approve_one_that_fails(&app).await?;
        approve_two_at_once(&app).await?;
        reject_the_last(&app).await?;
        approve_three_with_one_that_fails(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn proposals_decided_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn proposals_decided_on_a_desktop() {
    run(DESKTOP).await;
}
