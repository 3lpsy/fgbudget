//! What the server says about itself, at a phone's and a desktop's width: the notifications
//! feed with its unread badge, the admin's log and the status section of Settings. Each runs
//! against the fixture backend.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport, ensure, same};

/// The badge: on the More tab of a phone, beside Notifications in a desktop's sidebar.
fn badge(app: &App) -> &'static str {
    if app.is_phone() {
        ".tabs a[href='/more'] em"
    } else {
        ".side .nav a[href='/notifications'] em"
    }
}

async fn unread(app: &App, count: char, label: &str) -> Outcome {
    let script = format!(
        "document.querySelector(\"{}\")?.textContent.trim().startsWith('{count}')",
        badge(app)
    );
    app.page().wait(&script, label).await
}

/// How many matches of `selector` the page holds, once it holds exactly `count`.
async fn holds(app: &App, selector: &str, count: usize, label: &str) -> Outcome {
    let script = format!("document.querySelectorAll(\"{selector}\").length === {count}");
    app.page().wait(&script, label).await
}

/// The feed as it loads: unread marked, plain words, one meta line, a folded repeat and the
/// detail behind its disclosure.
async fn notices_read(app: &App) -> Outcome {
    let page = app.page();
    app.open("/more").await?;
    page.see("2 unread").await?;
    app.fits("more-unread").await?;
    app.open("/notifications").await?;
    page.see("New transactions could not be fetched from a bank")
        .await?;
    unread(app, '2', "two unread on the badge").await?;
    holds(
        app,
        ".nitem[data-unread='true']",
        2,
        "two blocks marked unread",
    )
    .await?;
    page.wait(
        "document.querySelector(\"[data-show='unread'] em\")?.textContent.trim() === '2' && document.querySelector(\"[data-show='all']\")?.getAttribute('aria-pressed') === 'true'",
        "the choice shows All, with the unread count beside Unread",
    )
    .await?;
    page.wait(
        "document.querySelector('.nbar [role=status]')?.textContent === '2 unread notifications'",
        "the unread count is said",
    )
    .await?;
    // Plain words for what the server calls its working copy, and a code the page does not know.
    page.see("The server rebuilt its copy of this budget")
        .await?;
    page.wait(
        "!document.body.innerText.includes('working copy') && !document.body.innerText.includes('declared')",
        "no jargon on the page",
    )
    .await?;
    page.see("Old data was tidied up").await?;
    page.wait(
        "document.querySelector(\"[data-notice='storage-tidied'] .nstep\")?.textContent.includes('Nothing to do.')",
        "an unknown code still says what next",
    )
    .await?;
    page.wait(
        "document.querySelector(\"[data-notice='mail-intake-failed'] .nmeta\")?.textContent === 'Background work · 3 hours ago'",
        "one plain meta line",
    )
    .await?;
    // Every severity is a word, not a color alone.
    page.wait(
        "['Error', 'Warning', 'Info'].every(word => [...document.querySelectorAll('.nsev')].some(e => e.textContent.trim() === word))",
        "each severity by name",
    )
    .await?;
    app.fits("notifications").await?;
    // The same failure in two budgets is one block that opens.
    let group = "[data-group='bank-sync-failed']";
    page.wait(
        &format!("document.querySelector(\"{group} .nmeta\")?.textContent === 'Bank sync · 2 notices · 5 times in all · latest 1 hour ago'"),
        "the folded repeat's line",
    )
    .await?;
    holds(
        app,
        &format!("{group} [data-notice]"),
        0,
        "the repeat starts folded",
    )
    .await?;
    page.click(&format!("{group} button[aria-expanded='false']"))
        .await?;
    holds(
        app,
        &format!("{group} [data-notice]"),
        2,
        "the repeat opens",
    )
    .await?;
    page.wait(
        &format!("document.querySelector(\"{group} button.nmore\")?.getAttribute('aria-expanded') === 'true'"),
        "the group says it is open",
    )
    .await?;
    page.see("Bank sync · 3 times in 2 days · latest 1 hour ago")
        .await?;
    page.see("Cabin · Bank sync · 2 times in 1 day · latest 6 hours ago")
        .await?;
    app.fits("notifications-group").await?;
    // The detail is behind a disclosure, as label and value lines.
    let invalid = "[data-notice='declared-invalid']";
    holds(app, ".ndetail", 0, "no detail before it is asked for").await?;
    page.click(&format!("{invalid} button.nmore")).await?;
    page.wait(
        &format!("document.querySelector(\"{invalid} button.nmore\")?.getAttribute('aria-expanded') === 'true' && [...document.querySelectorAll(\"{invalid} .ndetail dt\")].some(e => e.textContent === 'Problem 3')"),
        "the detail opens with one line per problem",
    )
    .await?;
    page.see("cabin-and-boat-shed.toml").await?;
    page.evaluate(&format!(
        "document.querySelector(\"{invalid}\").scrollIntoView()"
    ))
    .await?;
    app.fits("notifications-details").await
}

/// Marking, the All or Unread choice, the link of a next step and dismissing down to nothing.
async fn notices_change(app: &App) -> Outcome {
    let page = app.page();
    // On a phone the actions sit beneath the words, each a full touch target.
    if app.is_phone() {
        page.wait(
            "[...document.querySelectorAll('.nacts button')].every(e => e.getBoundingClientRect().height >= 44)",
            "every action is 44px high",
        )
        .await?;
        page.wait(
            "(() => { const item = document.querySelector(\"[data-notice='mail-intake-failed']\"); return item.querySelector('.nacts').getBoundingClientRect().top >= item.querySelector('.nstep').getBoundingClientRect().bottom - 1; })()",
            "the actions are beneath the words",
        )
        .await?;
    }
    page.click("[data-show='unread']").await?;
    holds(app, "[data-notice]", 2, "only the unread notices").await?;
    holds(app, "[data-group]", 0, "nothing folds among them").await?;
    page.click("[data-notice='mail-intake-failed'] .nacts .btn")
        .await?;
    unread(app, '1', "one unread after marking").await?;
    holds(
        app,
        "[data-notice]",
        1,
        "the marked one leaves the unread list",
    )
    .await?;
    page.click("[data-show='all']").await?;
    holds(
        app,
        ".nitem[data-unread='true']",
        1,
        "one block still unread",
    )
    .await?;
    // The choice outlives a look at another page: a next step's link, then back.
    page.click("[data-show='unread']").await?;
    holds(app, "[data-notice]", 1, "the unread list again").await?;
    page.click("[data-notice='bank-sync-failed'] a.nlink[href='/accounts']")
        .await?;
    page.wait(
        "location.pathname === '/accounts'",
        "the next step's link opens Accounts",
    )
    .await?;
    page.evaluate("history.back()").await?;
    page.wait(
        "location.pathname === '/notifications' && document.querySelector(\"[data-show='unread']\")?.getAttribute('aria-pressed') === 'true'",
        "back on the unread list",
    )
    .await?;
    page.press("Mark all read").await?;
    page.see("Marked 1 as read").await?;
    let gone = format!("!document.querySelector(\"{}\")", badge(app));
    page.wait(&gone, "the badge goes").await?;
    page.see("Nothing unread").await?;
    page.wait(
        "![...document.querySelectorAll('button')].some(e => e.textContent.trim() === 'Mark all read')",
        "nothing left to mark",
    )
    .await?;
    app.fits("notifications-empty").await?;
    page.press("Show all").await?;
    holds(
        app,
        "[data-group]",
        1,
        "everything again, the repeat folded",
    )
    .await?;
    holds(
        app,
        ".nitem[data-unread='true']",
        0,
        "nothing marked unread",
    )
    .await?;
    // Dismissing takes one away at a time, down to the quiet state.
    page.click("[data-group] button[aria-expanded='false']")
        .await?;
    for left in (0..6).rev() {
        page.click("[data-notice] button[data-act='dismiss']")
            .await?;
        holds(app, "[data-notice]", left, "one notice fewer").await?;
    }
    page.see("Dismissed").await?;
    page.see("All quiet").await?;
    app.fits("notifications-quiet").await
}

/// The admin's log: one bar that fits, local times, pieces that wrap whole, either order, a
/// range of time, a request chip, and more records by scrolling without losing the place.
async fn logs(app: &App) -> Outcome {
    let page = app.page();
    app.open(if app.is_phone() { "/more" } else { "/" }).await?;
    page.press("Logs").await?;
    page.see("slow request").await?;
    page.see("listening").await?;
    holds(app, "[data-level]", 50, "one page of records").await?;
    // The controls say what they do: no caption beside them, and no button to read on.
    page.wait(
        "!/Times are your local time|newest first|Show more/.test(document.querySelector('main#content').innerText)",
        "no caption and no Show more",
    )
    .await?;
    // The calendar sits left of Refresh, and both right of the search.
    page.wait(
        "(() => { const at = s => document.querySelector(s).getBoundingClientRect(); const range = at('.tb-a [aria-label=\"Time range\"]'); const refresh = [...document.querySelectorAll('.tb-a button')].find(b => b.textContent.includes('Refresh')).getBoundingClientRect(); return range.right <= refresh.left && at('#log-text').right <= range.left; })()",
        "search, then the calendar, then Refresh",
    )
    .await?;
    page.wait(
        "[...document.querySelectorAll('.ltime')].every(e => /^(\\d{1,2} \\w{3} )?\\d\\d:\\d\\d:\\d\\d$/.test(e.textContent.trim()))",
        "times to the second",
    )
    .await?;
    // The filters stay inside the screen, and nothing scrolls sideways to reach one.
    page.wait(
        "['#log-level', '#log-order', '#log-text', '.tb-a'].every(id => { const r = document.querySelector(id).getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; }) && getComputedStyle(document.querySelector('.tb')).overflowX === 'visible'",
        "the filters fit the width",
    )
    .await?;
    // A pair of a field is one piece: its name and value start on the same line.
    page.wait(
        "[...document.querySelectorAll('.lf')].every(e => { const r = e.getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth + 1; })",
        "every field piece is inside the screen",
    )
    .await?;
    if app.is_phone() {
        page.wait(
            "[...document.querySelectorAll('.lreq')].every(e => e.getBoundingClientRect().height >= 44)",
            "a request chip is 44px high",
        )
        .await?;
    }
    app.fits("logs").await?;
    // More records land under the ones on screen: no skeleton, and the place is kept.
    page.evaluate("window.__flashed = false; new MutationObserver(() => { if (document.querySelector('main#content .skel')) window.__flashed = true; }).observe(document.body, { childList: true, subtree: true }); window.scrollTo(0, document.documentElement.scrollHeight)").await?;
    let before = page.evaluate("Math.round(scrollY)").await?;
    holds(app, "[data-level]", 100, "two pages of records").await?;
    page.evaluate("window.scrollTo(0, document.documentElement.scrollHeight)")
        .await?;
    holds(app, "[data-level]", 128, "every record").await?;
    holds(app, ".lmore", 0, "nothing more to read").await?;
    let after = page.evaluate("Math.round(scrollY)").await?;
    ensure(
        after.as_f64() >= before.as_f64(),
        &format!("showing more moved the page up: {before} to {after}"),
    )?;
    app.fits("logs-scrolled").await?;
    page.press("Refresh").await?;
    holds(app, "[data-level]", 128, "a refresh keeps the records").await?;
    same(
        page.evaluate("Math.round(scrollY)").await?,
        after,
        "a refresh keeps the place",
    )?;
    same(
        page.evaluate("window.__flashed").await?,
        serde_json::json!(false),
        "a skeleton while more loaded",
    )?;
    // Oldest first starts from the top with the quiet stretch, before the server's last minutes.
    page.evaluate("window.scrollTo(0, 0)").await?;
    page.choose("#log-order", "oldest").await?;
    page.wait(
        "document.querySelectorAll('[data-level]').length === 50 && !document.querySelector('.llist').innerText.includes('listening')",
        "the oldest page",
    )
    .await?;
    page.choose("#log-order", "newest").await?;
    page.wait(
        "document.querySelector('.llist').innerText.includes('listening')",
        "the newest page again",
    )
    .await?;
    // A range: one press for a usual one, shown as a chip; exact ends in the same sheet.
    page.press("Time range").await?;
    page.see("Last 7 days").await?;
    page.wait(
        "['#log-from', '#log-to'].every(id => { const r = document.querySelector(id).getBoundingClientRect(); return r.left >= 0 && r.right <= innerWidth; })",
        "both ends fit the sheet",
    )
    .await?;
    app.fits("logs-range").await?;
    page.press("Last hour").await?;
    page.wait(
        "document.querySelector('#log-range')?.textContent.trim().startsWith('Since') && document.querySelector('#log-range').getBoundingClientRect().right <= innerWidth && !document.querySelector('.sheet')",
        "the range shows as a chip in sight and the sheet is closed",
    )
    .await?;
    holds(
        app,
        "[data-level]",
        50,
        "the last hour holds the fixture's log",
    )
    .await?;
    app.fits("logs-ranged").await?;
    page.press("Time range").await?;
    page.evaluate("(() => { const from = document.querySelector('#log-from'); from.value = '2099-01-01T00:00'; from.dispatchEvent(new Event('input', { bubbles: true })); })()").await?;
    page.press("Show").await?;
    page.see("No records match").await?;
    page.click("#log-range").await?;
    holds(app, "#log-range", 0, "the chip is removed").await?;
    holds(app, "[data-level]", 50, "any time again").await?;
    page.choose("#log-level", "warn").await?;
    holds(app, "[data-level]", 3, "warnings and errors only").await?;
    page.wait(
        "!document.body.innerText.includes('listening') && document.body.innerText.includes('bank sync failed')",
        "the quieter records are gone",
    )
    .await?;
    page.edit("#log-text", "slow").await?;
    page.evaluate("document.querySelector('#log-text').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))").await?;
    holds(app, "[data-level]", 2, "the two slow records").await?;
    page.evaluate("document.querySelector('#log-text').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))").await?;
    holds(app, "[data-level]", 3, "Escape clears the search").await?;
    page.wait(
        "document.querySelector('#log-text').value === ''",
        "the field is empty",
    )
    .await?;
    page.press("Show only request req-9d0e").await?;
    page.wait(
        "document.querySelector('[data-request-filter]')?.textContent.includes('req-9d0e')",
        "the request shows as a chip",
    )
    .await?;
    holds(app, "[data-level]", 2, "the records of that request").await?;
    app.fits("logs-narrowed").await?;
    page.click("[data-request-filter]").await?;
    holds(app, "[data-request-filter]", 0, "the chip is removed").await?;
    holds(app, "[data-level]", 3, "every warning and error again").await?;
    page.edit("#log-text", "no such words").await?;
    page.evaluate("document.querySelector('#log-text').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))").await?;
    page.see("No records match").await?;
    app.fits("logs-none").await?;
    page.press("Show everything").await?;
    holds(app, "[data-level]", 50, "the first page, unfiltered").await
}

/// Settings says which features are on and how the jobs last went.
async fn status(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings#about").await?;
    page.wait(
        "document.activeElement?.id === 'about'",
        "direct Settings fragment",
    )
    .await?;
    page.evaluate("document.querySelector('.settings-index a[href=\"#server\"]').focus()")
        .await?;
    page.press_enter().await?;
    page.wait(
        "location.hash === '#server' && document.activeElement?.id === 'server'",
        "keyboard link to Server",
    )
    .await?;
    page.see("Browser monitoring").await?;
    // By its text in the document: a tag is drawn in capitals. The switch says on or off only.
    page.wait(
        "/AI categorization\\s*On$/.test(document.querySelector('[data-switch=\"AI categorization\"]')?.textContent.trim() ?? '')",
        "the categorization switch, on and without the model",
    )
    .await?;
    // The model is named once, in Categorization.
    page.wait(
        "[...document.querySelectorAll('#ai-categorization .setting-value')].some(row => row.querySelector('.p')?.textContent === 'Model' && row.querySelector('.r')?.textContent === 'local-small')",
        "the model, in its own section",
    )
    .await?;
    page.wait(
        "document.querySelector('[data-job=\"bank-sync\"]')?.textContent.includes('Failed 12 min ago, next in 48 min')",
        "the failing job's line",
    )
    .await?;
    page.click("#background-jobs summary").await?;
    page.evaluate("document.querySelector('[data-job=\"bank-sync\"]').scrollIntoView()")
        .await?;
    app.fits("settings-server").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        notices_read(&app).await?;
        notices_change(&app).await?;
        logs(&app).await?;
        status(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_server_says_what_went_wrong_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_server_says_what_went_wrong_on_a_desktop() {
    run(DESKTOP).await;
}
