//! Reference data at a phone's and a desktop's width, on the fixture's five documents: the
//! summary, the state filter and search, a document's figures and text, a job run with a rule
//! and its outcome, a document pasted and one read from a file, an edit that keeps it for
//! good, a delete after a question, the off note on a server without it, and a list that pages.
//! One document for the writes, since a page load resets the fixture.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};
use serde_json::json;

const ROWS: &str = "document.querySelectorAll('.rdoc').length";
const RESULTS: &str = "document.querySelectorAll('.rres').length";

/// Waits until the first match of `selector` reads exactly `text`.
async fn reads(app: &App, selector: &str, text: &str) -> Outcome {
    let (found, wanted) = (json!(selector), json!(text));
    app.page()
        .wait(
            &format!("document.querySelector({found})?.textContent.trim() === {wanted}"),
            &format!("{selector} reads {text:?}"),
        )
        .await
}

async fn count(app: &App, what: &str, wanted: usize, label: &str) -> Outcome {
    app.page()
        .wait(&format!("{what} === {wanted}"), label)
        .await
}

/// Waits for a toast that says `text`, and presses its action when `action` names one.
async fn toast(app: &App, text: &str, action: Option<&str>) -> Outcome {
    let (said, act) = (json!(text), json!(action));
    let script = format!(
        "(() => {{ const t = [...document.querySelectorAll('.toast')].find(e => e.textContent.includes({said})); if (!t) return false; if ({act} === null) return true; const b = t.querySelector('.act'); if (!b || b.textContent !== {act}) return false; b.click(); return true; }})()"
    );
    app.page()
        .wait(&script, &format!("the toast says {text:?}"))
        .await
}

/// Opens the document whose row is titled `title`.
async fn open(app: &App, title: &str) -> Outcome {
    let wanted = json!(title);
    let script = format!(
        "(() => {{ const r = [...document.querySelectorAll('.rdoc')].find(e => e.querySelector('.p')?.textContent === {wanted}); if (!r) return false; r.click(); return true; }})()"
    );
    app.page().wait(&script, &format!("open {title}")).await?;
    reads(app, "#reference-title-shown", title).await
}

/// Through the sidebar on a desktop, through More on a phone: listed, since it is on.
async fn reach(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    if app.is_phone() {
        page.click(".tabs a[href='/more']").await?;
        page.click(".more a[href='/reference']").await?;
    } else {
        page.click(".side .nav a[href='/reference']").await?;
    }
    page.wait("document.querySelector('#reference-used')", "the summary")
        .await
}

async fn the_summary_and_the_list(app: &App) -> Outcome {
    let page = app.page();
    reads(app, "#reference-used", "3").await?;
    reads(app, "#reference-count-stale", "1").await?;
    reads(app, "#reference-limit", "5 of 50 kept").await?;
    count(app, ROWS, 5, "five documents").await?;
    reads(app, "#reference-count", "5 documents").await?;
    app.fits("reference").await?;
    page.choose("#reference-filter", "done").await?;
    count(app, ROWS, 1, "the done one").await?;
    page.choose("#reference-filter", "").await?;
    page.edit("#reference-search", "parcelbay").await?;
    count(app, ROWS, 2, "two order lists").await?;
    app.fits("reference-search").await?;
    page.edit("#reference-search", "").await?;
    count(app, ROWS, 5, "every document again").await
}

/// The order list's figures and text, then a job with one rule: two lines tie, a rule and
/// the model decide, two proposals wait, and the one-off document is done.
async fn a_job_runs_over_a_document(app: &App) -> Outcome {
    let page = app.page();
    open(app, "Parcelbay orders, November").await?;
    reads(app, "#reference-entries", "3").await?;
    reads(app, "#reference-passages", "2").await?;
    reads(app, "#reference-source", "parcelbay-orders.csv").await?;
    page.wait(
        "document.querySelector('#reference-text-shown')?.textContent.includes('Order 4471')",
        "the text",
    )
    .await?;
    app.fits("reference-document").await?;
    page.press("Run a job").await?;
    page.press("Add a rule").await?;
    page.edit("#reference-rule-0", "board game").await?;
    page.choose("#reference-rule-category-0", "cat-hobbies")
        .await?;
    app.fits("reference-job-sheet").await?;
    page.click("#reference-start").await?;
    toast(app, "Job started", None).await?;
    reads(app, "#reference-tied", "2").await?;
    reads(app, "#reference-by-rule", "1").await?;
    reads(app, "#reference-by-model", "1").await?;
    reads(app, "#reference-proposed", "2").await?;
    count(app, RESULTS, 2, "two decisions").await?;
    page.wait(
        "document.querySelector('#reference-proposals')",
        "where the proposals wait",
    )
    .await?;
    app.fits("reference-job").await?;
    page.press("The document").await?;
    page.wait(
        "document.querySelector('.rhead .tag')?.textContent === 'Done' && !document.querySelector('#reference-run')",
        "the document is done",
    )
    .await?;
    page.press("All documents").await?;
    count(app, ROWS, 5, "back on the list").await
}

async fn lifespan_choices_fit(app: &App) -> Outcome {
    let expression = r#"(() => {
        const group = document.querySelector('[role="radiogroup"][aria-label="Keep it"]');
        const hint = document.querySelector('#reference-lifespan-hint');
        if (!group || !hint) return false;
        const buttons = [...group.querySelectorAll('button')];
        const width = group.clientWidth / 3;
        return buttons.length === 3 && buttons.every(button =>
            Math.abs(button.getBoundingClientRect().width - width) <= 1 &&
            getComputedStyle(button).textAlign === 'center') &&
            hint.getBoundingClientRect().top >= group.getBoundingClientRect().bottom;
    })()"#;
    app.page()
        .wait(expression, "three equal retention choices above their help")
        .await
}

/// A pasted note kept until a day, opened from its toast, then kept for good with the pencil.
async fn a_document_is_pasted_and_edited(app: &App) -> Outcome {
    let page = app.page();
    page.click("#reference-add").await?;
    page.edit("#reference-title", "Garden notes").await?;
    page.edit(
        "#reference-text",
        "Corner Garden sells seeds.\n\nSeeds are Household.",
    )
    .await?;
    page.press("Until a day").await?;
    page.edit("#reference-until", "2026-12-31").await?;
    page.edit("#reference-terms", "corner garden").await?;
    lifespan_choices_fit(app).await?;
    app.fits("reference-add").await?;
    page.click("#reference-save").await?;
    toast(app, "Added Garden notes", Some("Open")).await?;
    reads(app, "#reference-title-shown", "Garden notes").await?;
    reads(app, "#reference-lifespan", "Until 2026-12-31").await?;
    reads(app, "#reference-terms-shown", "corner garden").await?;
    page.press("Edit Garden notes").await?;
    page.press("Until deleted").await?;
    lifespan_choices_fit(app).await?;
    app.fits("reference-edit").await?;
    page.click("#reference-edit-save").await?;
    toast(app, "Saved", None).await?;
    reads(app, "#reference-lifespan", "Until deleted").await
}

/// A text file read in the browser: its name titles the document and is all that is kept of it.
async fn a_document_is_read_from_a_file(app: &App) -> Outcome {
    let page = app.page();
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = dir.path().join("pantry-list.txt");
    std::fs::write(&file, "2026-11-12 Greenway Co-op Pantry 46.00\n").map_err(|e| e.to_string())?;
    page.press("All documents").await?;
    page.click("#reference-add").await?;
    page.wait(
        "document.querySelector('#reference-file')",
        "the file input",
    )
    .await?;
    let document = page.cdp("DOM.getDocument", json!({})).await?;
    let root = document["root"]["nodeId"].clone();
    let input = page
        .cdp(
            "DOM.querySelector",
            json!({ "nodeId": root, "selector": "#reference-file" }),
        )
        .await?;
    let path = file.to_string_lossy().into_owned();
    page.cdp(
        "DOM.setFileInputFiles",
        json!({ "files": [path], "nodeId": input["nodeId"] }),
    )
    .await?;
    page.wait(
        "document.querySelector('#reference-file-name')?.textContent.startsWith('pantry-list.txt')",
        "the file is read",
    )
    .await?;
    page.wait(
        "document.querySelector('#reference-title')?.value === 'pantry-list'",
        "its name titles it",
    )
    .await?;
    app.fits("reference-file").await?;
    page.click("#reference-save").await?;
    toast(app, "Added pantry-list", Some("Open")).await?;
    reads(app, "#reference-source", "pantry-list.txt").await?;
    reads(app, "#reference-entries", "1").await
}

/// A delete asks first and leaves for the list.
async fn a_document_is_deleted(app: &App) -> Outcome {
    let page = app.page();
    page.press("Delete pantry-list").await?;
    page.see("Its text and its jobs go.").await?;
    app.fits("reference-delete").await?;
    page.click("#reference-delete").await?;
    toast(app, "Deleted pantry-list", None).await?;
    count(app, ROWS, 6, "six documents").await
}

/// With reference data off the navigation leaves it out and the page says so plainly.
async fn off_on_a_basic_server(app: &App) -> Outcome {
    let page = app.page();
    app.open("/reference?as=basic").await?;
    page.wait("document.querySelector('#reference-off')", "the off note")
        .await?;
    app.fits("reference-off").await?;
    if app.is_phone() {
        app.open("/more?as=basic").await?;
        page.see("Settings").await?;
    }
    page.wait(
        "!document.querySelector(\".side .nav a[href='/reference'], .more a[href='/reference']\")",
        "no way to reference data",
    )
    .await
}

/// Fifty documents first, some with titles longer than a row; reaching the end lists the rest.
async fn a_large_household_pages(app: &App) -> Outcome {
    let page = app.page();
    app.open("/reference?as=large").await?;
    reads(app, "#reference-count", "The first 50").await?;
    count(app, ROWS, 50, "fifty documents").await?;
    app.fits("reference-large").await?;
    page.evaluate("document.querySelector('#reference-count').scrollIntoView()")
        .await?;
    count(app, ROWS, 75, "every document").await?;
    reads(app, "#reference-count", "75 documents").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        reach(&app).await?;
        the_summary_and_the_list(&app).await?;
        a_job_runs_over_a_document(&app).await?;
        a_document_is_pasted_and_edited(&app).await?;
        a_document_is_read_from_a_file(&app).await?;
        a_document_is_deleted(&app).await?;
        off_on_a_basic_server(&app).await?;
        a_large_household_pages(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn reference_data_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn reference_data_on_a_desktop() {
    run(DESKTOP).await;
}
