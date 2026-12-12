//! Personal grants can be revoked without changing other credentials or budget settings.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

async fn journey(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings#mcp").await?;
    page.wait("document.querySelector('#mcp')?.textContent.includes('budget-desktop') && document.querySelector('#mcp')?.textContent.includes('/mcp')", "the MCP endpoint and personal grant").await?;
    page.press("Revoke access for budget-desktop").await?;
    page.click("#mcp .confirm button:first-of-type").await?;
    page.wait(
        "!document.querySelector('#mcp .confirm') && !!document.querySelector('#mcp .grant-row')",
        "cancel keeps the grant",
    )
    .await?;
    page.press("Revoke access for budget-desktop").await?;
    page.click("#mcp .confirm button:last-of-type").await?;
    page.wait("document.querySelector('#mcp')?.textContent.includes('No active grants.') && !document.querySelector('#mcp .grant-row')", "revoking removes the grant").await?;
    page.wait(
        "document.querySelector('#api-keys')?.textContent.includes('Statement importer')",
        "personal API keys remain",
    )
    .await?;
    app.open("/settings?as=member#bank-connections").await?;
    page.wait("document.querySelector('#bank-connections')?.textContent.includes('Harborview') && !document.querySelector('#bank-connections .go')", "a member sees bank status without management actions").await?;
    app.open("/settings?as=abroad#formatting").await?;
    page.wait("document.querySelector('#formatting')?.textContent.includes('dd.MM.yyyy') && document.querySelector('#formatting')?.textContent.includes('1.234.567,89')", "the selected budget's locale").await?;
    app.fits("settings-budget-formatting").await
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
async fn settings_access_on_phone() {
    run(PHONE).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate"]
async fn settings_access_on_desktop() {
    run(DESKTOP).await
}
