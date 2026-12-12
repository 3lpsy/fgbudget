//! The household's main journeys at a phone's and a desktop's width: open the month, change
//! what a category is given, add a transaction with the number pad, accept an inbox
//! suggestion, meet a rule already there with Accept always, make and revoke an API key, and
//! narrow the activity log. Each runs against the fixture backend.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport, ensure, same};

/// November opens with $420 to budget; Groceries goes from 900 to 950 and to budget follows.
async fn budget_month(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.wait("document.querySelector('#to-budget')", "the month's band")
        .await?;
    same(
        app.text_of("#month").await?,
        "November 2026".into(),
        "the month shown",
    )?;
    same(app.text_of("#to-budget").await?, "$420".into(), "to budget")?;
    app.fits("budget").await?;
    page.press("Budgeted for Groceries: 900. Edit").await?;
    page.edit("#budget-cat-groceries", "950").await?;
    page.evaluate("document.querySelector('#budget-cat-groceries').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))").await?;
    page.wait(
        "document.querySelector('#to-budget')?.textContent === '$370'",
        "to budget drops by 50",
    )
    .await?;
    page.see("Budgeted 950 for Groceries").await?;
    page.press("Next month").await?;
    page.wait(
        "document.querySelector('#month')?.textContent === 'December 2026'",
        "December",
    )
    .await?;
    page.press("Previous month").await
}

/// The add button opens the sheet; 12.50 on the pad at a payee in Dining out lands in the list.
async fn quick_add(app: &App) -> Outcome {
    let page = app.page();
    app.open("/transactions").await?;
    page.see("Fernhill Market").await?;
    app.fits("transactions").await?;
    page.press("Add transaction").await?;
    page.wait("document.querySelector('.sheet .pad')", "the number pad")
        .await?;
    for key in ["1", "2", ".", "5"] {
        page.evaluate(&format!("[...document.querySelectorAll('.pad button')].find(b => b.textContent.trim() === '{key}').click()")).await?;
    }
    page.wait(
        "document.querySelector('.amt')?.getAttribute('aria-label')?.includes('12.5')",
        "the pad shows 12.5",
    )
    .await?;
    page.edit("#tx-payee", "Lantern Cafe").await?;
    app.pick("#tx-category", "din", "Dining out").await?;
    app.fits("quick-add").await?;
    page.press("Add").await?;
    page.see("Added \u{2212}12.50").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.wait(
        "[...document.querySelectorAll('.tx .p')].some(e => e.textContent === 'Lantern Cafe')",
        "the new row",
    )
    .await
}

/// The sure suggestion for Harbor Hardware is accepted and the inbox count drops by one.
async fn inbox(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox").await?;
    page.see("Harbor Hardware").await?;
    app.fits("inbox").await?;
    // The badge adds the seven proposals that wait to the inbox's seven.
    page.wait(
        "document.querySelector('nav [aria-current=page] em')?.textContent.startsWith('14')",
        "fourteen waiting",
    )
    .await?;
    // Pressed twice: the card takes one answer, so no "not found" follows the first.
    page.evaluate("(() => { const b = [...document.querySelectorAll('article.item')].find(e => e.querySelector('.head')?.textContent.includes('Harbor Hardware')).querySelector('.acts .btn'); b.click(); b.click(); })()")
        .await?;
    page.see("Filed under Household").await?;
    ensure(
        page.text(
            "document.querySelector('.toast.bad, article.item [role=alert]')?.textContent ?? ''",
        )
        .await?
        .is_empty(),
        "a second answer was refused",
    )?;
    page.wait("![...document.querySelectorAll('article.item .head')].some(e => e.textContent.includes('Harbor Hardware'))", "the item leaves").await?;
    page.wait(
        "document.querySelector('nav [aria-current=page] em')?.textContent.startsWith('13')",
        "thirteen waiting",
    )
    .await
}

/// Accept always on a payee whose rule files it elsewhere says so and offers to update that
/// rule rather than add a second; its Undo puts the category and the rule back.
async fn always_meets_a_rule(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox").await?;
    page.see("Quill Stationers").await?;
    let card = "[...document.querySelectorAll('article.item')].find(e => e.querySelector('.head')?.textContent.includes('Quill Stationers'))";
    page.wait(
        &format!("(() => {{ const b = [...({card})?.querySelectorAll('button') ?? []].find(b => b.textContent.trim() === 'Accept always'); if (!b) return false; b.click(); return true; }})()"),
        "press Accept always on the stationer's card",
    )
    .await?;
    page.wait(
        &format!("({card})?.querySelector('.hint.ask')?.textContent === 'A rule files Quill Stationers under Household. Update it to Hobbies and file this one now?'"),
        "it names the rule already there",
    )
    .await?;
    page.evaluate(&format!("({card}).scrollIntoView({{ block: 'center' }})"))
        .await?;
    app.fits("inbox-always-rule").await?;
    page.press("Update rule").await?;
    page.see("Filed 1 under Hobbies, now and from now on")
        .await?;
    page.press("Undo").await?;
    page.see("Put back 1").await
}

/// Settings leads an admin to the activity log: a connected tool's calls, recurring items and
/// proposals newest first a step at a time, the last step from the keyboard, then narrowed by
/// kind and by person.
async fn activity(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings").await?;
    page.click("#activity-link a").await?;
    page.see("The newest 50").await?;
    page.see("Alex approved a proposal").await?;
    page.see("Alex added a recurring item").await?;
    page.see("Connected tool · Propose set category, refused")
        .await?;
    app.fits("activity").await?;
    // The last step pressed from the keyboard: the button goes and the count line keeps the
    // focus, saying the whole count.
    page.focus("Show more").await?;
    page.press_enter().await?;
    page.wait(
        "document.activeElement?.id === 'activity-count' && document.activeElement.textContent === '72 entries'",
        "the count line takes the keyboard from the last Show more",
    )
    .await?;
    let rows = "[...document.querySelectorAll('.activity .rw')]";
    page.choose("#activity-kind", "tool.called").await?;
    page.wait(
        &format!("{rows}.length === 2 && {rows}.every(r => r.querySelector('.p').textContent === 'Sam used a tool')"),
        "only the connected tool's calls",
    )
    .await?;
    app.fits("activity-tools").await?;
    page.choose("#activity-kind", "proposal.rejected").await?;
    page.wait(
        &format!(
            "{rows}.length === 7 && {rows}.every(r => r.dataset.action === 'proposal.rejected')"
        ),
        "only the rejections",
    )
    .await?;
    page.choose("#activity-person", "user-alex").await?;
    page.wait(
        &format!("{rows}.length === 4 && {rows}.every(r => r.querySelector('.p').textContent === 'Alex rejected a proposal')"),
        "only Alex's rejections",
    )
    .await?;
    page.see("4 entries").await?;
    app.fits("activity-narrowed").await
}

/// A read-only key is made, its secret shown once, then revoked after the row asks.
async fn api_keys(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings").await?;
    page.see("Home dashboard").await?;
    app.fits("settings").await?;
    page.press("New key").await?;
    page.edit("#key-name", "Journey script").await?;
    // Two Enter presses make one key: the last step finds none left after its revoke.
    page.evaluate("for (let i = 0; i < 2; i++) document.querySelector('#key-name').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))").await?;
    page.wait(
        "document.querySelector('#key-secret')?.textContent.startsWith('fgb_')",
        "the secret once",
    )
    .await?;
    let secret = app.text_of("#key-secret").await?;
    ensure(
        secret.len() == 44,
        &format!("a 44-character secret, got {}", secret.len()),
    )?;
    app.fits("api-key-made").await?;
    page.press("Done").await?;
    page.wait(
        "!document.querySelector('#key-secret')",
        "the secret is gone",
    )
    .await?;
    ensure(
        !page
            .text("document.body.innerText")
            .await?
            .contains(&secret),
        "the secret is shown again",
    )?;
    page.see("Journey script").await?;
    page.press("Revoke Journey script").await?;
    page.see("Revoke Journey script?").await?;
    page.evaluate("[...document.querySelectorAll('.rw.confirm .btn')].find(b => b.textContent.trim() === 'Revoke').click()").await?;
    page.see("Key revoked").await?;
    page.wait(
        "!document.body.innerText.includes('Journey script')",
        "the key leaves the list",
    )
    .await
}

/// Every other page loads and fits.
async fn other_pages(app: &App) -> Outcome {
    for (path, ready, step) in [
        ("/accounts", "Reconcile", "accounts"),
        ("/accounts/acct-credit", "Cleared", "account"),
        ("/categories", "Emergency fund", "categories"),
        (
            "/categories/cat-groceries",
            "View all in Transactions",
            "category",
        ),
        (
            "/categories/groups/group-everyday",
            "Plan against spent",
            "category-group-fixture",
        ),
        (
            "/transactions?category=cat-dining",
            "Saffron Table",
            "transactions-in-category",
        ),
        ("/reports", "Spending by category", "reports"),
        ("/rules", "Payee is Fernhill Market", "rules"),
        ("/payees", "Fernhill Market", "payees"),
        ("/recurring", "Lumen Streaming", "recurring"),
        ("/mail", "Copper Kettle Cafe", "mail"),
        ("/reference", "Parcelbay orders, November", "reference"),
        ("/more", "Settings", "more"),
    ] {
        app.open(path).await?;
        app.page().see(ready).await?;
        app.fits(step).await?;
    }
    Ok(())
}

async fn explore_allocations(app: &App) -> Outcome {
    let page = app.page();
    app.open("/?as=reader").await?;
    page.focus("Breakdown").await?;
    page.press_enter().await?;
    page.wait("document.querySelector('.allocation-month')?.textContent === 'November 2026' && document.querySelectorAll('.allocation-donut circle').length > 1", "the selected month's allocations").await?;
    app.fits("reader-breakdown-groups").await?;
    page.press("All categories").await?;
    page.edit("#allocation-search", "grocer").await?;
    page.wait("document.querySelectorAll('.allocation-bars li').length === 1 && document.querySelector('.allocation-bars')?.textContent.includes('Groceries')", "one matching category").await?;
    app.fits("reader-breakdown-search").await?;
    page.evaluate("document.querySelector('#allocation-search').dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))").await?;
    page.wait(
        "!document.querySelector('.sheet') && document.activeElement === window.__focused",
        "return to Breakdown",
    )
    .await?;
    page.click("#to-budget").await?;
    page.wait(
        "document.querySelector('#breakdown-total')",
        "the separate To budget breakdown",
    )
    .await?;
    page.press("Done").await?;
    app.open("/reports").await?;
    page.press("3 months").await?;
    page.wait(
        "document.querySelectorAll('.report-month [role=rowheader]').length === 3",
        "three months in the trend",
    )
    .await?;
    page.click(".rank-row").await?;
    page.wait(
        "document.querySelectorAll('.report-detail dt').length === 3",
        "the category's three monthly amounts",
    )
    .await?;
    app.fits("report-category-detail").await
}

/// Monthly totals keeps each row to one line and one height, on a phone down to 320px.
async fn monthly_totals(app: &App) -> Outcome {
    let page = app.page();
    app.open("/reports").await?;
    page.wait(
        "document.querySelectorAll('.report-months.five [role=rowheader]').length === 6",
        "six months and the Uncategorized column",
    )
    .await?;
    app.one_line_rows(".report-month").await?;
    if !app.is_phone() {
        return Ok(());
    }
    page.viewport(320, app.viewport.height).await?;
    let narrow = async {
        app.one_line_rows(".report-month").await?;
        app.fits("reports-at-320").await
    }
    .await;
    page.viewport(app.viewport.width, app.viewport.height)
        .await?;
    narrow
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        budget_month(&app).await?;
        quick_add(&app).await?;
        inbox(&app).await?;
        always_meets_a_rule(&app).await?;
        api_keys(&app).await?;
        activity(&app).await?;
        other_pages(&app).await?;
        monthly_totals(&app).await?;
        explore_allocations(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_main_journeys_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_main_journeys_on_a_desktop() {
    run(DESKTOP).await;
}
