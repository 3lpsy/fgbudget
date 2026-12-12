//! Signing out leaves only the sign-in gate; its one button brings the budget back.
use fgbudget_e2e::{App, DESKTOP, Outcome};

async fn journey(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings").await?;
    page.press("Sign out").await?;
    page.wait(
        "document.querySelector('main.gate') && !document.querySelector('.app')",
        "the sign-in gate",
    )
    .await?;
    page.see("You are signed out.").await?;
    app.screenshot("signed-out").await?;
    page.press("Sign in").await?;
    page.wait(
        "document.querySelector('#to-budget')",
        "the budget after sign-in",
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn sign_out_then_in() {
    let Some(app) = App::start(DESKTOP).await else {
        return;
    };
    let outcome = journey(&app).await;
    app.finish(outcome).await;
}
