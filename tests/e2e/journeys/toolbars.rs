//! The row over every list, at a phone's, a tablet's and a desktop's width: the actions sit
//! at the right edge, the search and the filters share one row only where there is room,
//! every control in the row is one height, and no sentence stands beside a control.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, TABLET, Viewport};

/// Each page with a toolbar, and whether it has a search and filters to wrap.
const PAGES: [(&str, &str, bool); 10] = [
    ("/", "toolbar-budget", false),
    ("/transactions", "toolbar-transactions", true),
    ("/inbox", "toolbar-inbox", false),
    ("/categories", "toolbar-categories", true),
    ("/accounts", "toolbar-accounts", false),
    ("/payees", "toolbar-payees", false),
    ("/rules", "toolbar-rules", false),
    ("/recurring", "toolbar-recurring", true),
    ("/mail", "toolbar-mail", true),
    ("/reference", "toolbar-reference", true),
];

const CAPTIONS: [&str; 2] = [
    "to change or merge several at once",
    "to answer several at once",
];

async fn toolbar(app: &App, path: &str, step: &str, wraps: bool) -> Outcome {
    let page = app.page();
    app.open(path).await?;
    page.wait(
        "document.querySelector('main#content .tb .tb-a')",
        &format!("{path} has a toolbar with actions"),
    )
    .await?;
    let box_of = "(s => document.querySelector('main#content .tb ' + s)?.getBoundingClientRect())";
    page.wait(
        &format!(
            "(() => {{ const el = document.querySelector('main#content .tb'); const tb = el.getBoundingClientRect(); const pad = parseFloat(getComputedStyle(el).paddingRight); const a = {box_of}('.tb-a'); const last = [...document.querySelectorAll('main#content .tb .tb-a > *')].pop()?.getBoundingClientRect(); return last && Math.abs(tb.right - pad - last.right) <= 1 && a.width > 0; }})()"
        ),
        &format!("{path}: the actions end at the right edge"),
    )
    .await?;
    page.wait(
        "(() => { const hs = [...document.querySelectorAll('main#content .tb .btn, main#content .tb .chip, main#content .tb .tb-s .inp')].map(e => Math.round(e.getBoundingClientRect().height)); return hs.length > 0 && hs.every(h => h === hs[0]); })()",
        &format!("{path}: every control in the row is one height"),
    )
    .await?;
    if wraps {
        let same_row = app.viewport.width >= 900;
        page.wait(
            &format!(
                "(() => {{ const s = {box_of}('.tb-s'), f = {box_of}('.tb-f'), a = {box_of}('.tb-a'); if (!s || !f || !a) return false; const one = Math.abs(s.top - f.top) < 8; return one === {same_row} && (one || f.top > s.top); }})()"
            ),
            &format!("{path}: the filters share the search's row only on a wide screen"),
        )
        .await?;
    }
    for caption in CAPTIONS {
        page.wait(
            &format!("!document.querySelector('main#content').textContent.includes('{caption}')"),
            &format!("{path}: no caption beside a control"),
        )
        .await?;
    }
    app.fits(step).await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        for (path, step, wraps) in PAGES {
            toolbar(&app, path, step, wraps).await?;
        }
        Ok(())
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn toolbars_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn toolbars_on_a_tablet() {
    run(TABLET).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn toolbars_on_a_desktop() {
    run(DESKTOP).await;
}
