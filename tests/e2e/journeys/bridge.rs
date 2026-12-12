//! Bank connections and the optional features, at a phone's and a desktop's width: a range
//! synced and exported from the banks' menu, a refused and an accepted setup token, linking
//! a bank's accounts, a sync from the press to how it ended and its cooldown, unlinking,
//! disconnecting after its question, reconnecting, a sync seen from the inbox, the bank's
//! daily ceiling, a member's view, a bank that stopped answering, a first budget's empty
//! page, then the same pages on a server with every feature off.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport, same};

/// The banks' menu beside "Connect": a range is synced, with what the bank returned and what
/// the import did said per account, then exported as a CSV that imports nothing. The sheet is
/// the log's time range with days in place of moments.
async fn range_tools(app: &App) -> Outcome {
    let page = app.page();
    app.open("/accounts").await?;
    page.see("Meridian Bank").await?;
    page.press("More for banks").await?;
    same(
        page.text("[...document.querySelectorAll('.rmenu [role=menuitem]')].map(b => b.textContent.trim()).join('|')").await?,
        "Sync range|Export range".into(),
        "the banks' menu",
    )?;
    page.press("Sync range").await?;
    page.see("Asks the bank for these days again and imports what is missing.")
        .await?;
    same(
        page.text("(() => { const [from, to] = ['#bank-range-from', '#bank-range-to'].map(id => document.querySelector(id)); return [from.type, from.value, to.value].join('|'); })()").await?,
        "date|2026-11-09|2026-11-16".into(),
        "the days a range starts with",
    )?;
    page.edit("#bank-range-from", "2026-11-18").await?;
    page.see("This is before the start.").await?;
    page.edit("#bank-range-from", "2026-11-15").await?;
    app.fits("bank-range-sync").await?;
    page.click(".sheet .foot button").await?;
    page.see("3 posted and 1 pending, Nov 15 to Nov 16").await?;
    page.see("1 added, 0 updated, 2 unchanged, 1 skipped (1 not posted yet)")
        .await?;
    app.fits("bank-range-synced").await?;
    // The same days again bring nothing new: every row is matched by the bank's id.
    page.click(".sheet .foot button").await?;
    page.see("0 added, 0 updated, 3 unchanged, 1 skipped (1 not posted yet)")
        .await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;

    page.press("More for banks").await?;
    page.press("Export range").await?;
    page.see("Nothing is imported.").await?;
    page.choose("#bank-range-pending", "yes").await?;
    page.click(".sheet .foot button").await?;
    page.wait(
        "document.querySelector('#range-download')?.getAttribute('href')?.startsWith('data:text/csv;charset=utf-8,account_id%2Caccount_name')",
        "the CSV is ready to download",
    )
    .await?;
    same(
        page.text("document.querySelector('#range-download').getAttribute('download')")
            .await?,
        "simplefin-2026-11-09-to-2026-11-16.csv".into(),
        "the download's name",
    )?;
    page.see("3 posted and 1 pending").await?;
    app.fits("bank-range-exported").await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

/// A used token is refused beside the field and the same sheet takes a fresh one, which leads
/// to the bank's accounts: one becomes a new budget account, one feeds Retirement from a date.
async fn connect_and_link(app: &App) -> Outcome {
    let page = app.page();
    app.open("/accounts").await?;
    page.see("Meridian Bank").await?;
    // A connection is the link to the bridge: each institution it reaches has its own line
    // over the accounts it feeds there.
    page.see("SimpleFIN connection").await?;
    same(
        page.text(
            "[...document.querySelectorAll('.bk .bki')].map(e => e.textContent.trim()).join('|')",
        )
        .await?,
        "Kestrel Card: 1 account|Meridian Bank: 1 account|Harborview Savings: 1 account".into(),
        "the institutions under the connections",
    )?;
    same(
        page.text("(document.querySelector('.bk')?.querySelectorAll('.bka .p').length ?? 0) + ''")
            .await?,
        "2".into(),
        "the accounts under the first connection",
    )?;
    app.fits("bank-institutions").await?;
    same(
        page.text("[...document.querySelectorAll('.ac .st')].filter(e => e.scrollWidth > e.clientWidth + 1 || (e.lastElementChild && getComputedStyle(e.lastElementChild).textOverflow === 'ellipsis')).map(e => e.textContent.trim()).join('|')").await?,
        String::new(),
        "account status lines cut short",
    )?;
    page.press("Connect").await?;
    page.edit("#setup-token", "token-used-once").await?;
    page.click(".sheet .foot button").await?;
    page.see("The bank bridge refused that setup token. It may have been used already.")
        .await?;
    app.fits("bank-token-refused").await?;
    page.edit("#setup-token", "fresh-setup-token").await?;
    page.click(".sheet .foot button").await?;
    page.see("Rainy Day Savings").await?;
    same(
        app.text_of(".sheet .pick .bki").await?,
        "Larkspur Credit Union".into(),
        "the institution the offered accounts stand under",
    )?;
    page.choose("#link-0", "+new").await?;
    app.choose_named("#link-1", "Retirement").await?;
    page.edit("#link-start-1", "2026-10-01").await?;
    app.fits("bank-links").await?;
    page.press("Link").await?;
    page.see("Linked 2 accounts").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.wait(
        "[...document.querySelectorAll('.ac .nm')].some(e => e.textContent === 'Daily Checking')",
        "the account made from the bank's",
    )
    .await?;
    page.see("2 accounts. Not synced yet").await
}

/// Waits until the line under "Sync now" reads exactly `words`.
async fn sync_note(app: &App, words: &str, label: &str) -> Outcome {
    let expression = format!(
        "document.querySelector('#sync-note')?.textContent === {}",
        serde_json::json!(words)
    );
    app.page().wait(&expression, label).await
}

/// Where the first account row stands: a sync must never move it.
async fn first_row_top(app: &App) -> Outcome<String> {
    app.page()
        .text("String(Math.round(document.querySelector('.ac').getBoundingClientRect().top + scrollY))")
        .await
}

/// A press from the keyboard shows at once and keeps the button busy and focused, the line
/// follows the banks to how the sync ended, and the next press is told when to ask.
async fn sync(app: &App) -> Outcome {
    let page = app.page();
    // A quiet phone page keeps no empty box for the line; the press opens it.
    if app.is_phone() {
        same(
            page.text(
                "String(document.querySelector('#sync-note').getBoundingClientRect().height)",
            )
            .await?,
            "0".into(),
            "the quiet line's height on a phone",
        )?;
    }
    let pressed_from = first_row_top(app).await?;
    page.focus("Sync now").await?;
    page.press_enter().await?;
    page.wait(
        "window.__focused.textContent.trim() === 'Syncing\u{2026}' && window.__focused.getAttribute('aria-busy') === 'true' && document.activeElement === window.__focused && document.querySelector('#sync-note')?.textContent === ''",
        "the button itself says the sync is under way, keeps the focus, and no line is added",
    )
    .await?;
    let before = first_row_top(app).await?;
    if !app.is_phone() {
        same(
            before.clone(),
            pressed_from,
            "the first account's place while syncing",
        )?;
    }
    app.fits("bank-sync-pending").await?;
    sync_note(
        app,
        "Synced just now. Harborview Savings needs reconnecting.",
        "the line says how the sync ended",
    )
    .await?;
    same(
        first_row_top(app).await?,
        before.clone(),
        "the first account's place after the sync",
    )?;
    page.see("Larkspur Credit Union").await?;
    page.wait(
        "![...document.querySelectorAll('.ac .st, .rw .c')].some(e => e.textContent.includes('Syncing'))",
        "no account or bank is shown as syncing any more",
    )
    .await?;
    app.fits("bank-sync-result").await?;
    page.press("Sync now").await?;
    sync_note(
        app,
        "Your banks were checked a moment ago. You can sync again in 15 min.",
        "the cooldown says when",
    )
    .await?;
    same(
        first_row_top(app).await?,
        before,
        "the first account's place with the cooldown",
    )?;
    app.fits("bank-sync-cooldown").await
}

/// What the bank sheet's footer offers, by its buttons' words.
async fn footer(app: &App) -> Outcome<String> {
    app.page()
        .text("[...document.querySelectorAll('.sheet .foot button')].map(b => b.textContent.trim()).join('|')")
        .await
}

/// One account is unlinked in the bank's sheet. "Link" is the footer's one action;
/// disconnecting sits apart, asks first, can be backed out of, and then forgets the bank.
async fn unlink_and_disconnect(app: &App) -> Outcome {
    let page = app.page();
    page.press("Manage Larkspur Credit Union").await?;
    page.see("Feeds Retirement from Oct 1").await?;
    page.press("Unlink Rainy Day Savings").await?;
    page.see("Unlinked Rainy Day Savings").await?;
    page.wait(
        "document.querySelector('#link-1')",
        "the account can be linked again",
    )
    .await?;
    same(footer(app).await?, "Link".into(), "the bank sheet's footer")?;
    app.fits("bank-manage").await?;
    page.press("Disconnect this bank\u{2026}").await?;
    page.see("Disconnect Larkspur Credit Union?").await?;
    page.see("Its accounts become manual: you enter their transactions yourself. Everything it imported stays.").await?;
    same(
        footer(app).await?,
        "Keep connected|Disconnect".into(),
        "the question's answers",
    )?;
    app.fits("bank-disconnect").await?;
    page.press("Keep connected").await?;
    page.wait(
        "document.querySelector('.sheet .apart') && document.querySelector('#link-1')",
        "keeping the bank returns to its accounts",
    )
    .await?;
    page.see("Larkspur Credit Union").await?;
    page.press("Disconnect this bank\u{2026}").await?;
    page.press("Disconnect").await?;
    page.see("Disconnected Larkspur Credit Union").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.wait(
        "!document.body.innerText.includes('Larkspur Credit Union')",
        "the bank leaves the list",
    )
    .await
}

/// The savings bank's expired link takes a new token and syncs again.
async fn reconnect(app: &App) -> Outcome {
    let page = app.page();
    page.see("Bank link expired").await?;
    page.press("Reconnect Savings").await?;
    page.edit("#setup-token", "another-setup-token").await?;
    page.click(".sheet .foot .btn").await?;
    page.see("Bank reconnected").await?;
    page.wait(
        "!document.body.innerText.includes('Bank link expired')",
        "the link is mended",
    )
    .await
}

/// A bank whose link ended says so in its own sheet, with the way to renew it there. Then a
/// sync asked for on Accounts brings its purchase to the Inbox while that page is open: the
/// shell keeps looking, whatever page is shown.
async fn sync_seen_from_the_inbox(app: &App) -> Outcome {
    let page = app.page();
    app.open("/accounts").await?;
    page.press("Manage Harborview Savings").await?;
    page.see("This bank ended its link").await?;
    app.fits("bank-expired").await?;
    page.click("#bank-expired button").await?;
    page.see("Reconnect Harborview Savings").await?;
    page.press("Cancel").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    // One task presses both, so the inbox is on screen before the sync's first look, and the
    // fixture's sync ends only after several looks: nothing but the shell's watch shows it.
    page.wait(
        "(() => { const shown = e => e.getBoundingClientRect().width > 0; const sync = [...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Sync now' && !b.disabled); const inbox = [...document.querySelectorAll('nav a[href=\"/inbox\"]')].find(shown); if (!sync || !inbox) return false; sync.click(); inbox.click(); return true; })()",
        "press Sync now, then go to the inbox",
    )
    .await?;
    page.wait(
        "location.pathname === '/inbox' && document.querySelector('main#content .item')",
        "the inbox shows",
    )
    .await?;
    let loaded = page.evaluate("performance.timeOrigin").await?;
    page.see("Bramble Bakery").await?;
    same(
        page.evaluate("performance.timeOrigin").await?,
        loaded,
        "the document the purchase arrived in",
    )?;
    page.click("#inbox-types").await?;
    page.wait(
        "document.querySelector('.inbox-type-all .n')?.textContent === '15' && document.querySelector('.inbox-type-all input')?.checked && document.querySelector('[data-kind=Proposals] .n')?.textContent === '7'",
        "the type selector counts eight inbox items and seven proposals",
    )
    .await?;
    page.click("#inbox-types").await?;
    app.fits("bank-sync-inbox").await
}

/// A bridge that used its day of requests: the bank's sheet says so calmly with one way on,
/// and "Sync now" says when instead of starting.
async fn daily_ceiling(app: &App) -> Outcome {
    let page = app.page();
    app.open("/accounts").await?;
    page.press("Connect").await?;
    page.edit("#setup-token", "busy-setup-token").await?;
    page.click(".sheet .foot button").await?;
    page.see("Today's bank requests are used up").await?;
    page.see("Your bank allows only a few requests a day. You can try again in about 3 hours.")
        .await?;
    page.see("Accounts you already linked stay linked, and everything imported so far is safe.")
        .await?;
    same(
        footer(app).await?,
        "Done".into(),
        "the waiting sheet's footer",
    )?;
    same(
        page.text("document.querySelectorAll('.sheet .pick, .sheet [role=alert], .sheet .apart, .sheet .skel, .sheet .warn').length + ''").await?,
        "0".into(),
        "a list, an error or a way to disconnect on the waiting sheet",
    )?;
    app.fits("bank-links-waiting").await?;
    page.press("Done").await?;
    page.wait("!document.querySelector('.sheet')", "the sheet closes")
        .await?;
    page.press("Sync now").await?;
    sync_note(
        app,
        "Today's bank requests are used up. You can sync again in about 3 hours. Everything imported so far is safe.",
        "the ceiling says when instead of starting a sync",
    )
    .await?;
    page.wait(
        "[...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'Sync now' && !b.disabled)",
        "the button rests",
    )
    .await?;
    same(
        page.text("(document.querySelector('#sync-note')?.className ?? '') + ''")
            .await?,
        "body dim held".into(),
        "the waiting line's tone, its box held",
    )?;
    app.fits("bank-sync-waiting").await
}

/// A writer the budget is shared with reads who manages the banks, is offered no bank
/// control, and still syncs.
async fn member(app: &App) -> Outcome {
    let page = app.page();
    page.load(
        "/accounts?as=member",
        "document.querySelector('.app main#content .ac')",
    )
    .await?;
    page.wait(
        "document.querySelector('#banks-owner-only')?.textContent === \"Sam, the budget's owner, manages the bank connections. You can still sync.\"",
        "the line that says who manages the banks",
    )
    .await?;
    page.see("Meridian Bank").await?;
    page.see("Bank link expired").await?;
    let controls = page.text("[...document.querySelectorAll('button')].filter(b => ['Connect', 'Manage', 'Reconnect'].includes(b.textContent.trim())).length + ''").await?;
    same(controls, "0".into(), "bank controls offered to a member")?;
    // What is any writer's stays: the accounts themselves, and asking the banks for news.
    let kept = page.text("['Edit Savings', 'Reconcile Savings'].filter(l => document.querySelector(`button[aria-label=\"${l}\"]`)).length + [...document.querySelectorAll('button')].filter(b => ['Add account', 'Sync now'].includes(b.textContent.trim())).length + ''").await?;
    same(kept, "4".into(), "what a member is still offered")?;
    app.fits("accounts-member").await?;
    page.press("Sync now").await?;
    sync_note(
        app,
        "Synced just now. Harborview Savings needs reconnecting.",
        "a member's sync ends",
    )
    .await?;
    app.fits("accounts-member-synced").await
}

/// A bank that stopped answering: its connection says why once, with when it last worked,
/// its accounts say how old their numbers are, and "Sync now" warns that few requests are left.
async fn failed_sync(app: &App) -> Outcome {
    let page = app.page();
    page.load(
        "/accounts?as=failing",
        "document.querySelector('.app main#content .ac')",
    )
    .await?;
    page.see("2 accounts. SimpleFIN did not answer in time. Last worked 10 hours ago")
        .await?;
    page.see("2 of 20 bank requests left today. One more in about 2 hours")
        .await?;
    sync_note(
        app,
        "Only 2 bank requests left today for Kestrel Card, Meridian Bank.",
        "the line warns before a sync uses the last requests",
    )
    .await?;
    same(
        page.text("(document.querySelector('#sync-note')?.className ?? '') + ''")
            .await?,
        "body warn held".into(),
        "the warning's tone, its box held from the load",
    )?;
    // Read whole at either width: on a phone the warning wraps within its two lines.
    same(
        page.text("(() => { const note = document.querySelector('#sync-note'); return String(note.scrollWidth <= note.clientWidth && note.scrollHeight <= note.clientHeight); })()").await?,
        "true".into(),
        "the warning shown whole",
    )?;
    page.see("Last synced 10 hours ago").await?;
    same(
        page.text("[...document.querySelectorAll('.bk .rw .c.warn')].map(e => getComputedStyle(e).fontWeight).join('|')").await?,
        "600|600|600".into(),
        "the failed sync, its few requests and the expired link, each in the warning colour",
    )?;
    app.fits("bank-sync-failed").await
}

/// Someone's first budget has no account: the page says what one is for and offers both ways
/// to get one.
async fn first_run(app: &App) -> Outcome {
    let page = app.page();
    page.load(
        "/?as=newcomer",
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Our home").await?;
    page.press("Create budget").await?;
    page.wait(
        "document.querySelector('.app #to-budget')",
        "the new budget's month",
    )
    .await?;
    page.wait(
        "(() => { const a = [...document.querySelectorAll('nav a[href=\"/accounts\"]')].find(e => e.getBoundingClientRect().width > 0); if (!a) return false; a.click(); return true; })()",
        "go to the accounts",
    )
    .await?;
    page.see("No accounts yet").await?;
    page.see("Add the places your money lives, such as checking, savings and cards. Enter them by hand, or connect a bank to keep them up to date.").await?;
    let offered = page.text("[...document.querySelectorAll('.empty button')].map(b => b.textContent.trim()).join('|')").await?;
    same(
        offered,
        "Add account|Connect".into(),
        "the ways to a first account",
    )?;
    app.fits("accounts-first-run").await
}

/// With the features on, settings names the model and what it may apply.
async fn settings_on(app: &App) -> Outcome {
    let page = app.page();
    app.open("/settings").await?;
    page.wait(
        "document.querySelector('#ai-categorization .sec .n')?.textContent === 'On' && [...document.querySelectorAll('#ai-categorization .setting-value')].map(row => [row.querySelector('.p')?.textContent, row.querySelector('.r')?.textContent].join(':')).join('|') === 'Model:local-small|Sure from:80%|Auto-apply:Off|Auto-apply threshold:90%'",
        "the model and confidence settings have separate values",
    ).await?;
    app.fits("settings-features").await
}

/// A server with every optional feature off: one quiet line per page and no dead control.
async fn features_off(app: &App) -> Outcome {
    let page = app.page();
    page.load("/?as=basic", "document.querySelector('#to-budget')")
        .await?;
    page.press("Accounts").await?;
    page.wait(
        "document.querySelector('#banks-off')?.textContent === \"Bank sync is off. Turned on, it brings in your bank's transactions by itself. The server's configuration turns it on.\"",
        "the accounts page says what bank sync is and where it is switched on",
    )
    .await?;
    app.fits("accounts-features-off").await?;
    let offered = page.text("[...document.querySelectorAll('button')].filter(b => ['Sync now', 'Connect', 'Manage', 'Reconnect'].includes(b.textContent.trim())).length + ''").await?;
    same(offered, "0".into(), "bank controls without bank sync")?;
    same(
        page.text("[...document.querySelectorAll('.ac .st')].filter(e => !e.textContent.trim().startsWith('Not linked')).length + ''").await?,
        "0".into(),
        "accounts not kept by hand",
    )?;
    page.press("Inbox").await?;
    page.see("The inbox is off").await?;
    page.see("It fills from bank sync and forwarded receipts.")
        .await?;
    app.fits("inbox-features-off").await?;
    if app.is_phone() {
        page.click(".tabs a[href='/more']").await?;
    }
    page.press("Settings").await?;
    page.wait(
        "document.querySelector('#banks-off') && document.querySelector('#ai-categorization .sec .n')?.textContent === 'Off'",
        "bank sync and AI categorization are off",
    ).await?;
    same(
        app.text_of("#banks-off").await?,
        "Bank sync is off. Turned on, it brings in your bank's transactions by itself. The server's configuration turns it on.".into(),
        "bank sync off note",
    )?;
    app.fits("settings-features-off").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        range_tools(&app).await?;
        connect_and_link(&app).await?;
        sync(&app).await?;
        unlink_and_disconnect(&app).await?;
        reconnect(&app).await?;
        settings_on(&app).await?;
        sync_seen_from_the_inbox(&app).await?;
        daily_ceiling(&app).await?;
        member(&app).await?;
        failed_sync(&app).await?;
        first_run(&app).await?;
        features_off(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn banks_and_optional_features_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn banks_and_optional_features_on_a_desktop() {
    run(DESKTOP).await;
}
