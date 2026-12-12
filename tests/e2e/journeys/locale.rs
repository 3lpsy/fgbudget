//! A budget whose Actual client set its own Format (`dot-comma`, `dd.MM.yyyy`), at a phone's and
//! a desktop's width: amounts, the number pad and the days read that way. Each step loads the
//! fixture's `?as=abroad` household, which a fresh page load resets.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

/// Whether the cell at `selector` reads as `−1.234,50`: points between groups, a comma before
/// the cents.
fn reads_dot_comma(selector: &str) -> String {
    format!(
        "/^[\u{2212}+]?[0-9]{{1,3}}(\\.[0-9]{{3}})*,[0-9]{{2}}$/.test(document.querySelector(\"{selector}\")?.textContent.trim() ?? '')"
    )
}

/// Whether the page writes cents after a comma and never after a point.
const PAGE_READS_DOT_COMMA: &str = "/[0-9],[0-9]{2}(?![0-9])/.test(document.body.innerText) && !/[0-9]\\.[0-9]{2}(?![0-9])/.test(document.body.innerText)";

/// Whether the page groups thousands with points, never commas, and writes no cents after a
/// point. The budget's month has whole figures only.
const PAGE_GROUPS_WITH_POINTS: &str = "/[0-9]\\.[0-9]{3}(?![0-9])/.test(document.body.innerText) && !/[0-9],[0-9]{3}(?![0-9])/.test(document.body.innerText) && !/[0-9]\\.[0-9]{2}(?![0-9])/.test(document.body.innerText)";

/// The budget's figures are written `$6.000`.
async fn budget(app: &App) -> Outcome {
    let page = app.page();
    app.open("/?as=abroad").await?;
    page.wait(
        "document.querySelector('#to-budget')",
        "the month's figures",
    )
    .await?;
    page.wait(PAGE_GROUPS_WITH_POINTS, "thousands grouped with points")
        .await?;
    app.fits("abroad-budget").await?;
    for _ in 0..24 {
        let previous = page
            .text("document.querySelector('#month').textContent")
            .await?;
        page.press("Next month").await?;
        page.wait(
            &format!("document.querySelector('#month').textContent !== '{previous}'"),
            "the next budget month",
        )
        .await?;
    }
    page.wait(
        "document.querySelector('#month').textContent === 'November 2028' && document.querySelector('[aria-label=\"Next month\"]').disabled",
        "next month stops at the budget horizon",
    ).await
}

/// The days of the list put the day first, and 12,5 on the pad lands as 12,50.
async fn transactions(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions?as=abroad").await?;
    page.see("Fernhill Market").await?;
    page.wait(
        "/^(Today, )?[A-Z][a-z]{2} [0-9]{1,2} [A-Z][a-z]{2}$/.test(document.querySelector('h2.day')?.closest('section')?.getAttribute('aria-label') ?? '')",
        "a day header with the day first",
    )
    .await?;
    page.wait(&reads_dot_comma("h2.day .n"), "a day's sum in dot-comma")
        .await?;
    page.wait(PAGE_READS_DOT_COMMA, "the rows in dot-comma")
        .await?;
    app.fits("abroad-transactions").await?;
    page.press("Add transaction").await?;
    page.wait("document.querySelector('.sheet .pad')", "the number pad")
        .await?;
    page.wait(
        "document.querySelector('#tx-date')?.value === '16.11.2026'",
        "the transaction date in budget order",
    )
    .await?;
    page.edit("#tx-date", "15.11.2026").await?;
    for key in ["1", "2", ",", "5"] {
        page.evaluate(&format!("[...document.querySelectorAll('.pad button')].find(b => b.textContent.trim() === '{key}').click()")).await?;
    }
    page.wait(
        "document.querySelector('.amt')?.getAttribute('aria-label')?.endsWith('12,5')",
        "the pad shows 12,5",
    )
    .await?;
    page.edit("#tx-payee", "Lantern Cafe").await?;
    app.pick("#tx-category", "din", "Dining out").await?;
    app.fits("abroad-pad").await?;
    page.press("Add").await?;
    page.see("Added \u{2212}12,50").await
}

/// The spending report's axis writes its figures with the budget's decimal mark.
async fn reports(app: &App) -> Outcome {
    let page = app.page();
    app.open("/reports?as=abroad").await?;
    page.wait(
        "[...document.querySelectorAll('svg text')].some(e => e.textContent.startsWith('$')) && ![...document.querySelectorAll('svg text')].some(e => /[0-9]\\.[0-9]/.test(e.textContent))",
        "the axis in the budget's marks",
    )
    .await?;
    app.fits("abroad-reports").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        budget(&app).await?;
        transactions(&app).await?;
        reports(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn a_budget_with_its_own_format_reads_that_way_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn a_budget_with_its_own_format_reads_that_way_on_a_desktop() {
    run(DESKTOP).await;
}
