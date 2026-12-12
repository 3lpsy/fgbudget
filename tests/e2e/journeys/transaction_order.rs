//! Reordering the register keeps original transaction dates and puts missing history last.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

async fn journey(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    page.choose("#tx-sort", "categorized_at").await?;
    page.wait("document.querySelector('.txs .tx .p')?.textContent.includes('Copper Kettle Cafe') && [...document.querySelectorAll('.txs .day')].at(-1)?.textContent === 'No category change recorded'", "latest categorized row and unknowns last").await?;
    page.choose("#tx-direction", "asc").await?;
    page.wait("document.querySelector('.txs .tx .p')?.textContent.includes('Northwind Fuel') && [...document.querySelectorAll('.txs .day')].at(-1)?.textContent === 'No category change recorded'", "earliest known change and unknowns last").await?;
    app.fits("register-category-order").await?;
    page.choose("#tx-direction", "desc").await?;
    page.wait(
        "document.querySelector('.txs .tx .p')?.textContent.includes('Copper Kettle Cafe')",
        "original categorized transaction",
    )
    .await?;
    page.click(".txs button.tx").await?;
    page.press("Ignore transaction").await?;
    page.press("Confirm ignore").await?;
    page.press("Ignored transactions").await?;
    page.wait(r#"document.querySelector('section[aria-label="Ignored transactions"]')?.textContent.includes('Copper Kettle Cafe')"#,"ignored transaction with its payee").await?;
    app.fits("ignored-register").await?;
    page.press("Restore").await?;
    page.wait(r#"document.querySelector('section[aria-label="Ignored transactions"]')?.textContent.includes('No ignored transactions')"#,"restored transaction leaves ignored list").await?;
    page.press("Back to transactions").await?;
    page.wait(
        "document.querySelector('.txs .tx .p')?.textContent.includes('Copper Kettle Cafe')",
        "same transaction and category history after restore",
    )
    .await?;
    page.choose("#tx-direction", "asc").await?;
    page.choose("#tx-sort", "amount").await?;
    page.wait("!document.querySelector('.txs .day') && document.querySelector('.txs .tx .a')?.textContent.startsWith('−') && !!document.querySelector('.txs .tx .posted-day')", "signed amount order with original date").await?;
    page.choose("#tx-direction", "desc").await?;
    page.wait(
        "document.querySelector('.txs .tx .a')?.textContent.startsWith('+')",
        "highest signed amount first",
    )
    .await?;
    page.choose("#tx-sort", "date").await?;
    page.wait(
        "!!document.querySelector('.txs .day .n') && !document.querySelector('.txs .posted-day')",
        "default day groups restored",
    )
    .await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = journey(&app).await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate"]
async fn transaction_order_on_phone() {
    run(PHONE).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate"]
async fn transaction_order_on_desktop() {
    run(DESKTOP).await
}
