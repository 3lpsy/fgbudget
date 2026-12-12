//! Merging two transactions that are one, at a phone's and a desktop's width, on the fixture's
//! Saffron Table pair: merge from the sheet, see the mark, split apart, then merge two picked
//! rows and undo it from the toast. One document throughout, since a page load resets the fixture.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

/// The list's rows for the pair, by payee and day: earlier months hold the payee too.
const ROWS: &str = "[...document.querySelectorAll('button.tx')].filter(e => e.querySelector('.p')?.textContent === 'Saffron Table' && e.closest('section')?.getAttribute('aria-label') === 'Fri Nov 13')";

async fn rows(app: &App, count: usize, label: &str) -> Outcome {
    app.page()
        .wait(&format!("{ROWS}.length === {count}"), label)
        .await
}

async fn said_split_apart(app: &App) -> Outcome {
    app.page()
        .wait(
            "[...document.querySelectorAll('.toast')].some(e => e.textContent.includes('Split apart'))",
            "the toast says Split apart",
        )
        .await
}

/// Opens the entered transaction's sheet, or the merged one's: both are in Dining out.
async fn open_entered(app: &App) -> Outcome {
    let page = app.page();
    page.evaluate(&format!(
        "{ROWS}.find(e => e.textContent.includes('Dining out')).click()"
    ))
    .await?;
    page.wait(
        "document.querySelector('.sheet[aria-label=\"Edit transaction\"] .pad')",
        "the transaction's sheet",
    )
    .await
}

/// Merge with… offers the bank's twin first; one press merges and the row carries the mark.
async fn merge_from_the_sheet(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    rows(app, 2, "the pair is listed twice").await?;
    open_entered(app).await?;
    app.fits("merge-sheet-actions").await?;
    // What was typed is not lost to the merge: it is saved first.
    page.edit("#tx-notes", "with the neighbours").await?;
    page.press("Save, then merge with\u{2026}").await?;
    page.see("Saved \u{2212}64.00").await?;
    let first =
        "document.querySelector('.sheet[aria-label=\"Merge with\"] .pick[role=list] button.rw')";
    page.wait(first, "the candidates").await?;
    page.wait(
        &format!("['Saffron Table', 'Bank', '64.00', 'Credit card', 'Fri Nov 13'].every(text => {first}.textContent.includes(text))"),
        "the bank's twin is offered first, with its source",
    )
    .await?;
    app.fits("merge-candidates").await?;
    page.evaluate(&format!("{first}.click()")).await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.wait(UNDO, "the toast offers the undo").await?;
    rows(app, 1, "one row is left").await?;
    page.wait(
        &format!("{ROWS}[0].querySelector('.tag')?.textContent === 'Merged'"),
        "the row is marked as merged",
    )
    .await?;
    app.fits("merged").await
}

/// The merged transaction's sheet explains Split apart; it brings the bank's row back, and the
/// pair is not offered again.
async fn split_apart(app: &App) -> Outcome {
    let page = app.page();
    open_entered(app).await?;
    page.see("Split apart brings back the transaction that was merged into this one.")
        .await?;
    app.fits("split-apart").await?;
    page.press("Split apart").await?;
    said_split_apart(app).await?;
    rows(app, 2, "both rows are back").await?;
    page.wait(
        "![...document.querySelectorAll('.tx .tag')].some(e => e.textContent === 'Merged')",
        "no row is marked",
    )
    .await?;
    open_entered(app).await?;
    page.wait(
        "!document.querySelector('#split-apart-hint')",
        "nothing left to split apart",
    )
    .await?;
    page.press("Merge with\u{2026}").await?;
    page.wait(
        "document.querySelector('.sheet[aria-label=\"Merge with\"] :is(#merge-none, .pick[role=list])')",
        "the candidates load",
    )
    .await?;
    page.wait(
        "![...document.querySelectorAll('.sheet .pick[role=list] button.rw')].some(e => e.textContent.includes('Saffron Table'))",
        "the pair is not offered again",
    )
    .await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

/// Select, two rows, Merge: one row again, and the toast's Undo brings both back.
async fn merge_two_picked_and_undo(app: &App) -> Outcome {
    let page = app.page();
    page.press("Select").await?;
    page.evaluate(&format!("{ROWS}.forEach(e => e.click())"))
        .await?;
    page.wait(
        "document.querySelector('#sel-count')?.textContent.trim() === '2 selected'",
        "two rows are picked",
    )
    .await?;
    page.wait(
        &format!("{ROWS}.every(e => e.getAttribute('aria-pressed') === 'true' && e.querySelector('.ck.on'))"),
        "both rows say they are picked",
    )
    .await?;
    page.wait("!document.querySelector('.sheet')", "a pick opens no sheet")
        .await?;
    app.fits("merge-picked").await?;
    page.press("Merge").await?;
    rows(app, 1, "the two picked rows are one").await?;
    page.wait(
        "!document.querySelector('.pickbar')",
        "picking ends with the merge",
    )
    .await?;
    page.press("Undo").await?;
    said_split_apart(app).await?;
    rows(app, 2, "the undo brings both back").await?;
    page.wait(
        "!document.querySelector('.toast .act')",
        "the undo is spent",
    )
    .await
}

/// The toast that confirms a merge, with its Undo.
const UNDO: &str = "[...document.querySelectorAll('.toast')].some(e => e.textContent.includes('Merged into one') && e.querySelector('.act')?.textContent === 'Undo')";

/// The inbox's possible duplicate shows the same two rows with the bank's badge, and offers
/// Merge and Not a duplicate; a merge there has the same undo. A page load resets the fixture.
async fn merge_from_the_inbox(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox").await?;
    let item = "document.querySelector('article.item[aria-label^=\"Possible duplicate\"]')";
    page.wait(
        &format!("{item}?.querySelectorAll('.pick .rw').length === 2 && [...{item}.querySelectorAll('.pick .tag')].some(t => t.textContent === 'Bank')"),
        "the pair, with the bank's badge",
    )
    .await?;
    page.wait(
        &format!("['Merge', 'Not a duplicate'].every(label => [...{item}.querySelectorAll('.acts button')].some(b => b.textContent.trim() === label))"),
        "both answers",
    )
    .await?;
    page.evaluate(&format!("{item}.scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("inbox-duplicate").await?;
    page.evaluate(&format!(
        "[...{item}.querySelectorAll('.acts button')].find(b => b.textContent.trim() === 'Merge').click()"
    ))
    .await?;
    page.wait(UNDO, "the toast offers the undo").await?;
    page.wait(&format!("!{item}"), "the item is answered")
        .await?;
    app.fits("inbox-merged").await?;
    page.press("Undo").await?;
    said_split_apart(app).await
}

/// The day's rows of 500.00: the transfer's two sides and the arrival the bank reported.
const TRANSFER_DAY: &str = "[...document.querySelectorAll('button.tx')].filter(e => e.closest('section')?.getAttribute('aria-label') === 'Sat Nov 14' && e.textContent.includes('500.00'))";

/// A transfer's sheet offers the bank's own record of the money arriving in the other
/// account as the other side of the transfer. Merging takes that row; the undo brings it back.
async fn merge_a_transfers_other_side(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    let listed = |count: usize| format!("{TRANSFER_DAY}.length === {count}");
    page.wait(&listed(3), "both sides and the bank's arrival")
        .await?;
    page.evaluate(&format!(
        "{TRANSFER_DAY}.find(e => e.textContent.includes('\u{2212}500.00')).click()"
    ))
    .await?;
    page.wait(
        "document.querySelector('.sheet[aria-label=\"Edit transaction\"] .pad')",
        "the transfer's sheet",
    )
    .await?;
    page.press("Merge with\u{2026}").await?;
    let first =
        "document.querySelector('.sheet[aria-label=\"Merge with\"] .pick[role=list] button.rw')";
    page.wait(
        &format!("['Deposit', 'Bank', '500.00', 'Savings', 'other side of the transfer'].every(text => {first}?.textContent.includes(text))"),
        "the arrival is offered as the other side of the transfer",
    )
    .await?;
    app.fits("merge-counterpart").await?;
    page.evaluate(&format!("{first}.click()")).await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.wait(UNDO, "the toast offers the undo").await?;
    page.wait(&listed(2), "the arrival is merged into the other side")
        .await?;
    page.press("Undo").await?;
    said_split_apart(app).await?;
    page.wait(&listed(3), "the undo brings the arrival back")
        .await
}

/// The category field opens a list under a search box: grouped while nothing is typed, the
/// best match highlighted while typing, the arrows move, Escape closes only the list and
/// Enter picks. What was picked is offered first the next time.
async fn pick_a_category_by_typing(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    page.press("Add transaction").await?;
    page.click("#tx-category").await?;
    page.wait(
        "document.activeElement?.id === 'tx-category-search' && document.querySelectorAll('.pk .pkg').length > 1 && document.querySelector('.pk [role=option]')?.textContent.trim() === 'No category'",
        "the list opens grouped, the search has the keyboard and No category comes first",
    )
    .await?;
    app.fits("picker-open").await?;
    page.edit("#tx-category-search", "HO").await?;
    page.wait(
        "document.querySelector('.pk .pko.on .trunc')?.textContent === 'Household' && !document.querySelector('.pk .pkg')",
        "typing narrows it without case, best match highlighted",
    )
    .await?;
    app.fits("picker-search").await?;
    let key = |key: &str| {
        format!(
            "document.querySelector('#tx-category-search').dispatchEvent(new KeyboardEvent('keydown', {{ key: '{key}', bubbles: true, cancelable: true }}))"
        )
    };
    page.evaluate(&key("Escape")).await?;
    page.wait(
        "!document.querySelector('.pk') && document.querySelector('.sheet .pad') && document.activeElement?.id === 'tx-category'",
        "Escape closes the list alone and hands the keyboard back",
    )
    .await?;
    page.click("#tx-category").await?;
    page.edit("#tx-category-search", "ou").await?;
    page.wait(
        "document.querySelectorAll('.pk [role=option]').length > 1",
        "several match",
    )
    .await?;
    let second = page
        .text("document.querySelectorAll('.pk [role=option] .trunc')[1].textContent")
        .await?;
    page.evaluate(&key("ArrowDown")).await?;
    page.wait(
        "document.querySelectorAll('.pk [role=option]')[1].classList.contains('on') && document.querySelector('#tx-category-search').getAttribute('aria-activedescendant') === 'tx-category-opt-1'",
        "the arrow moves the highlight",
    )
    .await?;
    page.evaluate(&key("Enter")).await?;
    page.wait(
        &format!("!document.querySelector('.pk') && document.querySelector('#tx-category').textContent.trim() === {}", serde_json::json!(second)),
        "Enter picks the highlighted one",
    )
    .await?;
    page.click("#tx-category").await?;
    page.wait(
        &format!("(() => {{ const rows = [...document.querySelectorAll('.pk .pkl > *')]; const at = rows.findIndex(r => r.textContent === 'Recent'); return at > 0 && rows[at + 1].querySelector('.trunc').textContent === {}; }})()", serde_json::json!(second)),
        "what was picked is offered first as recent",
    )
    .await?;
    page.evaluate(&key("Escape")).await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

/// Asked from the bank's row, the twin someone entered in an Actual client says Phone.
async fn the_entered_twin_says_phone(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    rows(app, 2, "the pair is listed twice").await?;
    page.evaluate(&format!(
        "{ROWS}.find(e => e.textContent.includes('Needs a category')).click()"
    ))
    .await?;
    page.press("Merge with\u{2026}").await?;
    page.wait(
        "document.querySelector('.sheet[aria-label=\"Merge with\"] .pick[role=list] button.rw .tag')?.textContent === 'Phone'",
        "the first candidate is from a phone",
    )
    .await?;
    app.fits("merge-candidates-from-a-phone").await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        the_entered_twin_says_phone(&app).await?;
        merge_from_the_sheet(&app).await?;
        split_apart(&app).await?;
        merge_two_picked_and_undo(&app).await?;
        merge_from_the_inbox(&app).await?;
        merge_a_transfers_other_side(&app).await?;
        pick_a_category_by_typing(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn merge_and_split_apart_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn merge_and_split_apart_on_a_desktop() {
    run(DESKTOP).await;
}
