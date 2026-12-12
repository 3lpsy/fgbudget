//! The Rules page at a phone's and a desktop's width, over a household of 194 rules: the list
//! shows its first 50 and grows as its end is reached, asking again when a step lands with
//! the end still in sight, and the search box asks the server for the rules whose wording
//! holds what was typed.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

const ROWS: &str = "document.querySelectorAll('.rules button.rw').length";

/// Hides the rows, also those of later steps, so the list's end stays in sight however many
/// land. A constructed sheet, because the page's CSP refuses an inline style.
const NO_ROWS: &str = "(() => { const sheet = new CSSStyleSheet(); sheet.replaceSync('.rules button.rw { display:none }'); document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet]; })()";

/// Fifty rows first; reaching the end adds a step, and an end still in sight when a step lands
/// asks again, until every rule is listed.
async fn the_list_grows(app: &App) -> Outcome {
    let page = app.page();
    app.open("/rules?as=large").await?;
    page.see("The first 50").await?;
    page.wait(&format!("{ROWS} === 50"), "fifty rules, not all of them")
        .await?;
    app.fits("rules-first-step").await?;
    page.evaluate("document.querySelector('#rule-count').scrollIntoView()")
        .await?;
    // A look that chains a further step is right too, so the count is not pinned to 100.
    page.wait(&format!("{ROWS} >= 100"), "reaching the end adds a step")
        .await?;
    app.fits("rules-grown").await?;
    // From 50 again with the end never leaving sight: only an end that asks again on each
    // landed step gets past 100.
    app.open("/rules?as=large").await?;
    page.see("The first 50").await?;
    page.evaluate(NO_ROWS).await?;
    page.see("194 rules").await?;
    page.wait(
        &format!("{ROWS} === 194 && !document.querySelector('.rules .count .btn')"),
        "every rule, and nothing more to show",
    )
    .await
}

/// A search narrows on the server and keeps the box, its text and the keyboard where they are.
async fn the_search_narrows(app: &App) -> Outcome {
    let page = app.page();
    app.open("/rules?as=large").await?;
    page.see("The first 50").await?;
    page.evaluate("document.querySelector('#rule-search').focus()")
        .await?;
    page.edit("#rule-search", "shop 77").await?;
    page.wait(&format!("{ROWS} === 1"), "one rule says shop 77")
        .await?;
    page.see("1 rule").await?;
    page.wait(
        "document.querySelector('.rules button.rw .p')?.textContent.includes('SHOP 77')",
        "the rule found is the one searched for",
    )
    .await?;
    page.wait(
        "document.activeElement?.id === 'rule-search' && document.activeElement.value === 'shop 77'",
        "the search box keeps the keyboard and its text",
    )
    .await?;
    app.fits("rules-search").await?;
    // The then sentence is searched as well as the when.
    page.edit("#rule-search", "category 3.3").await?;
    page.wait(
        &format!("{ROWS} > 0 && [...document.querySelectorAll('.rules button.rw .c')].every(c => c.textContent.includes('Category 3.3'))"),
        "rules found by what they do",
    )
    .await?;
    page.edit("#rule-search", "no rule says this").await?;
    page.see("Nothing matches").await?;
    page.wait(
        "document.querySelector('#rule-search') && document.querySelector('.rules .tb .tb-a')",
        "the toolbar stays over an empty result",
    )
    .await?;
    app.fits("rules-search-empty").await?;
    page.press("Clear search").await?;
    page.see("The first 50").await?;
    page.wait(
        "document.querySelector('#rule-search').value === ''",
        "the box is cleared",
    )
    .await
}

async fn a_recurring_match_is_created_and_edited(app: &App) -> Outcome {
    let page = app.page();
    app.open("/rules").await?;
    page.press("New rule").await?;
    app.pick("#condition-value-0", "Brightline", "Brightline Energy")
        .await?;
    page.press("Add condition").await?;
    page.choose("#condition-field-1", "Amount").await?;
    page.choose("#condition-op-1", "is between").await?;
    page.edit("#condition-value-1", "-120.00").await?;
    page.edit("#condition-upper-1", "-60.00").await?;
    page.press("Add condition").await?;
    page.choose("#condition-field-2", "Scheduled date").await?;
    page.choose("#condition-value-2", "any").await?;
    page.press("Add rule").await?;
    page.see("Add a Link to recurring item action to use Scheduled date")
        .await?;
    page.click("#action-summary-0").await?;
    page.choose("#action-field-0", "Link to recurring item")
        .await?;
    page.choose("#recurring-mode-0", "new").await?;
    page.edit("#recurring-name-0", "Meter payment").await?;
    page.choose("#recurring-cadence-0", "monthly").await?;
    page.edit("#recurring-date-0", "2026-11-24").await?;
    page.press("Add action").await?;
    app.pick("#action-value-1", "Groceries", "Groceries")
        .await?;
    page.evaluate("document.querySelector('#condition-summary-2').focus()")
        .await?;
    page.wait(
        "document.activeElement?.getAttribute('aria-label') === 'On any date'",
        "focus the scheduled date sentence",
    )
    .await?;
    page.press_enter().await?;
    page.wait("document.querySelector('#condition-summary-2').ariaExpanded === 'true' && document.querySelector('#action-summary-1').ariaExpanded === 'false'", "Enter opens one row and closes the previous row").await?;
    app.fits("recurring-rule-signed-range").await?;
    page.press("Add rule").await?;
    page.see("Rule added").await?;
    page.edit("#rule-search", "Meter payment").await?;
    page.wait(
        "document.querySelectorAll('.rules .rw').length===1",
        "find the new rule by its recurring item",
    )
    .await?;
    page.click(".rules .rw").await?;
    page.see("On any date").await?;
    page.see("Set category Groceries").await?;
    page.click("#action-summary-0").await?;
    page.wait("document.querySelector('#recurring-date-0')?.value === '11/24/2026' && document.querySelector('#recurring-name-0')?.value === 'Meter payment'","reopen owned schedule in the same rule").await?;
    page.choose("#recurring-cadence-0", "quarterly").await?;
    page.press("Save").await?;
    page.see("Rule saved").await?;
    page.wait("!document.querySelector('.sheet')", "saved rule closed")
        .await?;
    page.press("New rule").await?;
    app.pick("#condition-value-0", "Lumen Streaming", "Lumen Streaming")
        .await?;
    page.click("#action-summary-0").await?;
    page.choose("#action-field-0", "Link to recurring item")
        .await?;
    app.pick("#recurring-item-0", "Lumen Streaming", "Lumen Streaming")
        .await?;
    page.press("Add rule").await?;
    page.see("Rule added").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        the_list_grows(&app).await?;
        the_search_narrows(&app).await?;
        a_recurring_match_is_created_and_edited(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_rules_page_and_searches_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_rules_page_and_searches_on_a_desktop() {
    run(DESKTOP).await;
}
