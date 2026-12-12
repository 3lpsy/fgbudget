//! The budget's action row and the group rows, at a phone's, a tablet's and a desktop's width:
//! Budget actions stay clear of the column names, and in a group's row
//! the chevron, the name and its marks share one vertical centre with the totals, or on a
//! phone sit above them when a word of the name would not fit beside them, on Budget and on
//! Categories. A long name is cut after two lines, never inside a word, and keeps its title.
//! A 10-character figure widens the columns and the table stays in sight, and the band above
//! it wraps rather than run under the rail.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, TABLET, Viewport};

/// The middle of an element, and of a group name's shown lines (a range would count the cut ones).
const MID: &str = "const mid = r => r.top + r.height / 2; const box = e => mid(e.getBoundingClientRect()); const words = e => box(e.querySelector('.two')); const seen = e => e.getBoundingClientRect().width > 1;";

/// Every group row of the budget table: chevron, name and marks on one centre, and the totals
/// on it too or together on a line of their own under the name.
fn budget_rows() -> String {
    format!(
        "(() => {{ {MID} const rows = [...document.querySelectorAll('.tg:not(.income)')]; return rows.length > 0 && rows.every(row => {{ const c = box(row.querySelector('.nm .icbtn')); const marks = [words(row.querySelector('.nm .name')), ...[...row.querySelectorAll('.nm .tag')].filter(seen).map(box)]; const totals = [...row.querySelectorAll('.tf > .n')].filter(seen).map(box); const line = totals[0] > row.querySelector('.nm').getBoundingClientRect().bottom ? totals[0] : c; return totals.length >= 3 && marks.every(p => Math.abs(p - c) <= 1.5) && totals.every(p => Math.abs(p - line) <= 1.5); }}); }})()"
    )
}

/// Every group row of Categories: the name, the marks on its line and the row's buttons.
fn category_rows() -> String {
    format!(
        "(() => {{ {MID} const rows = [...document.querySelectorAll('.cg')]; return rows.length > 0 && rows.every(row => {{ const name = row.querySelector('.nm .name'); const c = words(name); const beside = [...row.querySelectorAll('.nm .tag')].filter(t => t.getBoundingClientRect().top < name.getBoundingClientRect().bottom); const parts = [...beside, ...[...row.querySelectorAll(':scope > .n, .act .icbtn')].filter(seen)].map(box); return parts.every(p => Math.abs(p - c) <= 1.5); }}); }})()"
    )
}

/// The two budget views stay together, with room for Add group to wrap on a phone.
async fn action_row(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.wait(
        "document.querySelector('main#content .tb .tb-a')",
        "the budget's action row",
    )
    .await?;
    page.wait(
        r#"(() => {
            const buttons = [...document.querySelectorAll('main .tb-a .btn')];
            if (buttons.map(b => b.textContent.trim()).join('|') !== 'Savings goal|Breakdown|Add group') return false;
            if (!buttons[0].querySelector('svg')) return false;
            const [goal, breakdown, add] = buttons.map(b => b.getBoundingClientRect());
            const beside = (a, b) => Math.abs(a.top - b.top) <= 1 && a.right <= b.left;
            const hit = innerWidth < 900 ? 44 : 34;
            return beside(goal, breakdown) && (beside(breakdown, add) || add.top >= breakdown.bottom)
                && buttons.every(b => {
                    const r = b.getBoundingClientRect();
                    return r.left >= 0 && r.right <= innerWidth && r.height >= hit &&
                        b.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
                });
        })()"#,
        "Savings goal and Breakdown share a row and all three actions have visible hit targets",
    )
    .await?;
    page.wait(
        "(() => { const tb = document.querySelector('main#content .tb').getBoundingClientRect(); const th = document.querySelector('.th'); return tb.bottom <= th.getBoundingClientRect().top + 1 && !th.querySelector('button, a'); })()",
        "the action row ends above the column names, which hold no control",
    )
    .await?;
    page.wait(
        "!document.body.innerText.includes('Set a savings goal')",
        "the goal control is named Savings goal",
    )
    .await?;
    page.wait(&budget_rows(), "budget group rows share one centre")
        .await?;
    app.fits("budget-action-row").await?;
    page.press("Savings goal").await?;
    page.wait(
        "document.querySelector('.sheet[aria-label=\"Savings goal\"], .sheet #goal-target')",
        "the goal sheet opens",
    )
    .await
}

/// The long group name: two lines at most, no word split across them, the whole name as the
/// link's title.
const LONG_NAME: &str = "(() => { const name = [...document.querySelectorAll('.tg .nm .name, .cg .nm .name')].find(e => e.textContent.includes('Household upkeep')); const text = name?.querySelector('.two'); if (!text || text.firstChild?.nodeType !== Node.TEXT_NODE) return false; const line = parseFloat(getComputedStyle(text).lineHeight); const range = document.createRange(); const isWhole = [...text.textContent.matchAll(/\\S+/g)].every(m => { range.setStart(text.firstChild, m.index); range.setEnd(text.firstChild, m.index + m[0].length); const tops = [...range.getClientRects()].map(r => Math.round(r.top)); return tops.length > 0 && tops.every(t => t === tops[0]); }); return isWhole && name.title === text.textContent && name.title.endsWith('never ends') && text.getBoundingClientRect().height <= 2 * line + 2; })()";
const TO_LONG_NAME: &str = "[...document.querySelectorAll('.tg .nm .name, .cg .nm .name')].find(e => e.textContent.includes('Household upkeep'))?.scrollIntoView({ block: 'center' })";

/// The large household has a group whose name is longer than two lines of its row hold.
async fn long_names(app: &App) -> Outcome {
    let page = app.page();
    app.open("/?as=large").await?;
    page.see("Category 20.10").await?;
    page.wait(&budget_rows(), "budget group rows with a long name")
        .await?;
    page.wait(LONG_NAME, "the long group name: two lines of whole words")
        .await?;
    page.evaluate(TO_LONG_NAME).await?;
    app.fits("budget-long-group").await
}

/// The table with a 10-character figure: in sight with its group sum, on the wider columns.
const WIDE_TABLE: &str = "(() => { const t = document.querySelector('[role=table][aria-label^=\"Budget for\"]'); if (!t?.classList.contains('figs-wide')) return false; const r = t.getBoundingClientRect(); const sum = [...t.querySelectorAll('.tg .n')].find(n => n.textContent.trim() === '10,000,700')?.getBoundingClientRect(); return r.width > 300 && r.height > 300 && !!sum && sum.width > 40 && sum.right <= innerWidth; })()";

/// The band's figures and its goal stay inside the band, so none runs under the rail beside it.
const BAND_INSIDE: &str = "(() => { const band = document.querySelector('.band'); if (!band) return false; const edge = band.getBoundingClientRect().right + 1; return [...band.querySelectorAll('*')].every(e => e.getBoundingClientRect().right <= edge); })()";

/// Groceries given 10,000,000: the figure takes ten characters, and the table stays.
async fn wide_figures(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.press("Budgeted for Groceries: 900. Edit").await?;
    page.edit("#budget-cat-groceries", "10000000").await?;
    page.evaluate("document.querySelector('#budget-cat-groceries').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))").await?;
    page.wait(
        WIDE_TABLE,
        "the table, on its wider columns, shows a 10-character sum",
    )
    .await?;
    page.wait(&budget_rows(), "budget group rows with a 10-character sum")
        .await?;
    page.wait(BAND_INSIDE, "the band keeps its figures and goal inside it")
        .await?;
    app.fits("budget-wide-figures").await
}

async fn categories(app: &App) -> Outcome {
    let page = app.page();
    for (path, ready, step) in [
        ("/categories", "Emergency fund", "categories-group-rows"),
        (
            "/categories?as=large",
            "Category 20.10",
            "categories-long-group",
        ),
    ] {
        app.open(path).await?;
        page.see(ready).await?;
        page.wait(&category_rows(), "category group rows share one centre")
            .await?;
        if path.contains("large") {
            page.wait(LONG_NAME, "the long group name on Categories")
                .await?;
            page.evaluate(TO_LONG_NAME).await?;
        }
        app.fits(step).await?;
    }
    page.wait(
        "[...document.querySelectorAll('.cg .act .icbtn, .cr .act .icbtn')].every(b => (b.getAttribute('aria-label') ?? '').match(/^(Edit|New category in) ./))",
        "each row button says what it edits or adds",
    )
    .await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        action_row(&app).await?;
        long_names(&app).await?;
        categories(&app).await?;
        wide_figures(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn budget_rows_line_up_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn budget_rows_line_up_on_a_tablet() {
    run(TABLET).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn budget_rows_line_up_on_a_desktop() {
    run(DESKTOP).await;
}
