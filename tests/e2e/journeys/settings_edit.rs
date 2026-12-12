//! An admin edits server settings a section at a time; a member is offered none of it.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

const SURE: &str = "FGBUDGET_INBOX_SURE_CONFIDENCE";
const THRESHOLD: &str = "FGBUDGET_INBOX_AUTO_CONFIDENCE";

fn row(key: &str) -> String {
    format!("document.querySelector('[data-setting={key}]')")
}

/// The pencil opens one section, a value out of range is caught, and a row the environment
/// decides stays text.
async fn open_and_refuse(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings#ai-categorization").await?;
    page.press("Edit AI categorization").await?;
    page.wait(
        &format!("!!document.getElementById('setting-{SURE}') && document.querySelector('#recurring .sec .icbtn').disabled"),
        "the section's fields, and the other sections' pencils held",
    )
    .await?;
    page.edit(&format!("#setting-{THRESHOLD}"), "120").await?;
    page.wait(
        &format!("{}.textContent.includes('Enter 0 to 100') && [...document.querySelectorAll('#ai-categorization .sec .btn')].find(b => b.textContent.trim() === 'Save').disabled", row(THRESHOLD)),
        "the range under its field, and Save held",
    )
    .await?;
    page.press("Show all 8").await?;
    let locked = row("FGBUDGET_CATEGORIZER_BASE_URL");
    page.wait(
        &format!("{locked}?.textContent.includes('Env') && !{locked}.querySelector('input')"),
        "a row the environment decides is marked and has no field",
    )
    .await?;
    app.fits("settings-editing").await
}

/// One save for the section: one toast, and the changed row waits for the restart.
async fn save(app: &App) -> Outcome {
    let page = app.page();
    page.edit(&format!("#setting-{THRESHOLD}"), "95").await?;
    page.edit(&format!("#setting-{SURE}"), "85").await?;
    page.press("Save").await?;
    page.see("Saved. Restart the server to apply.").await?;
    page.wait(
        &format!("{}.textContent.includes('85% after restart') && !document.querySelector('#ai-categorization input') && !document.querySelector('#recurring .sec .icbtn').disabled", row(SURE)),
        "the saved row waits for a restart and the page is a view again",
    )
    .await
}

/// Cancel forgets what was typed, a section with nothing to save has no pencil, and a member
/// gets the rows alone.
async fn cancel_and_read_only(app: &App) -> Outcome {
    let page = app.page();
    page.press("Edit Recurring").await?;
    page.edit("#setting-FGBUDGET_RECURRING_HISTORY_DAYS", "365")
        .await?;
    page.press("Cancel").await?;
    let history = row("FGBUDGET_RECURRING_HISTORY_DAYS");
    page.wait(
        &format!("!document.querySelector('#recurring input') && {history}.textContent.includes('800 days') && !{history}.textContent.includes('after restart')"),
        "cancel leaves the row as it was",
    )
    .await?;
    page.wait(
        "document.querySelector('#general')?.textContent.includes('Flag') && !document.querySelector('#general .sec .icbtn')",
        "a section of locked rows offers no edit",
    )
    .await?;
    app.open("/settings?as=member#ai-categorization").await?;
    page.wait(
        "document.querySelector('#ai-categorization')?.textContent.includes('Sure from') && !document.querySelector('#ai-categorization .sec .icbtn') && !document.querySelector('#ai-categorization button.link') && !document.querySelector('#general')",
        "a member sees the rows without edit, the other settings or their sections",
    )
    .await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        open_and_refuse(&app).await?;
        save(&app).await?;
        cancel_and_read_only(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate"]
async fn settings_edit_on_phone() {
    run(PHONE).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate"]
async fn settings_edit_on_desktop() {
    run(DESKTOP).await
}
