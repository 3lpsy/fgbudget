//! Desktop and mobile drawer journeys use invented fixture conversations and require a person
//! to decide each proposal. One document keeps the fixture's writes through a journey.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

const ROWS: &str = "document.querySelectorAll('.chat-row').length";
const ANSWER: &str =
    "[...document.querySelectorAll(\".chat-msg[data-role='assistant']\")].pop()?.textContent ?? ''";

async fn count(app: &App, what: &str, wanted: usize, label: &str) -> Outcome {
    app.page()
        .wait(&format!("{what} === {wanted}"), label)
        .await
}

/// Waits until the newest answer holds `text`.
async fn answered(app: &App, text: &str) -> Outcome {
    let wanted = serde_json::json!(text);
    app.page()
        .wait(
            &format!("({ANSWER}).includes({wanted})"),
            &format!("the answer says {text:?}"),
        )
        .await
}

async fn ask(app: &App, text: &str) -> Outcome {
    let page = app.page();
    page.edit("#chat-message", text).await?;
    page.press("Send").await
}

/// Drawer controls preserve a draft and the open conversation at both widths.
async fn reach(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    let toggle = ".top button[aria-label='Assistant']";
    page.click(toggle).await?;
    page.edit("#chat-message", "Draft survives").await?;
    page.click("button[aria-label='Full screen Assistant']")
        .await?;
    page.click("button[aria-label='Restore Assistant']").await?;
    if !app.is_phone() {
        page.wait(
            "document.querySelector('.assistant-grip')?.getBoundingClientRect().width > 0",
            "restored resize handle",
        )
        .await?;
        let drawer_width =
            "document.querySelector('#assistant-drawer').getBoundingClientRect().width";
        let before = page.evaluate(drawer_width).await?;
        page.evaluate("document.querySelector('.assistant-grip').focus()")
            .await?;
        for kind in ["keyDown", "keyUp"] {
            page.cdp("Input.dispatchKeyEvent", serde_json::json!({
                "type": kind, "key": "ArrowRight", "code": "ArrowRight", "windowsVirtualKeyCode": 39
            })).await?;
        }
        page.wait(
            &format!("{drawer_width} < {before}"),
            "keyboard narrows the drawer",
        )
        .await?;
    }
    page.click("button[aria-label='Minimize Assistant']")
        .await?;
    page.click("button[aria-label='Reopen Assistant']").await?;
    page.click("button[aria-label='Minimize Assistant']")
        .await?;
    page.click("button[aria-label='Close Assistant tab']")
        .await?;
    page.click(toggle).await?;
    page.wait(
        "document.querySelector('#chat-message')?.value === 'Draft survives'",
        "draft preserved",
    )
    .await?;
    page.edit("#chat-message", "").await?;
    page.see("Ask about this budget").await?;
    app.fits("assistant-new").await
}

/// The earlier conversation: its words, its two lookups on one closed line and then each.
async fn the_earlier_conversation(app: &App) -> Outcome {
    let page = app.page();
    if app.is_phone() {
        page.press("Conversations").await?;
        count(app, ROWS, 1, "one conversation").await?;
        app.fits("assistant-list").await?;
    }
    page.click(".chat-row").await?;
    answered(app, "Dining came in over").await?;
    page.wait(
        "document.querySelector('.chat-steps summary')?.textContent.includes('2 tool calls: get_month, search_transactions')",
        "the folded steps",
    )
    .await?;
    app.fits("assistant-earlier").await?;
    page.click(".chat-steps summary").await?;
    count(
        app,
        "document.querySelectorAll('.chat-steps[open] li').length",
        2,
        "each step",
    )
    .await?;
    app.fits("assistant-steps").await
}

/// Deleted after the row asks: the list is empty and the page starts over.
async fn the_conversation_is_deleted(app: &App) -> Outcome {
    let page = app.page();
    page.press("Delete").await?;
    page.see("Delete this conversation?").await?;
    app.fits("assistant-delete").await?;
    page.click(".confirm .btn.dan").await?;
    page.see("Conversation deleted").await?;
    count(app, ROWS, 0, "no conversation").await?;
    page.see("Ask about this budget").await
}

/// A question is answered from the accounts; a change becomes a proposal with a link to the
/// inbox's Proposals, where it waits.
async fn a_question_and_a_proposal(app: &App) -> Outcome {
    let page = app.page();
    ask(app, "Which accounts do I have?").await?;
    page.click("button[aria-label='Minimize Assistant']")
        .await?;
    page.click("button[aria-label='Close Assistant tab']")
        .await?;
    page.click(".top button[aria-label='Assistant']").await?;
    answered(app, "open accounts").await?;
    count(app, ROWS, 1, "the new conversation is listed").await?;
    page.wait(
        "document.querySelector('.chat-head h2')?.textContent === 'Which accounts do I have?'",
        "its title",
    )
    .await?;
    app.fits("assistant-answered").await?;
    ask(app, "This response can be stopped").await?;
    page.press("Stop").await?;
    page.wait(
        "!Array.from(document.querySelectorAll('button')).some(b=>b.textContent.trim()==='Stop')",
        "turn stopped",
    )
    .await?;
    ask(app, "Please suggest a category for the vet visits").await?;
    answered(app, "Nothing changes until you approve it").await?;
    page.wait(
        "document.querySelector('.chat-prop')?.textContent.includes('Proposed:')",
        "the proposal's line",
    )
    .await?;
    app.fits("assistant-proposed").await?;
    page.wait(
        "document.querySelector('.chat-prop .prows')",
        "proposal preview",
    )
    .await?;
    page.press("Approve").await?;
    page.wait(
        "document.querySelector('.chat-prop')?.textContent.includes('applied') && document.querySelector('.toast .act')?.textContent === 'Undo'",
        "manually approved with undo",
    ).await?;
    page.press("Undo").await?;
    page.wait(
        "[...document.querySelectorAll('.toast')].some(e => e.textContent.includes('Undone'))",
        "approval undone",
    )
    .await?;
    ask(app, "Suggest a category for the vet visits again").await?;
    page.press("Reject").await?;
    page.wait(
        "[...document.querySelectorAll('.chat-prop')].some(p => p.textContent.includes('rejected'))",
        "manual decision",
    )
    .await?;
    app.fits("assistant-rejected").await
}

/// A sign-in that may only read: marked so, answered, and nothing proposed or deleted.
async fn a_reader_proposes_nothing(app: &App) -> Outcome {
    let page = app.page();
    app.open("/assistant?as=reader").await?;
    page.wait(
        "document.querySelector('.chat-head')?.textContent.includes('Reads only')",
        "reader role",
    )
    .await?;
    ask(app, "Please suggest a category for the vet visits").await?;
    answered(app, "This chat can only read").await?;
    page.wait(
        "!document.querySelector('#assistant-drawer .chat-prop') && ![...document.querySelectorAll('#assistant-drawer button')].some(b => b.textContent.trim() === 'Delete')",
        "no proposal and no delete",
    )
    .await?;
    app.fits("assistant-reader").await
}

/// Off, the navigation leaves it out and the page says so plainly.
async fn off_on_a_basic_server(app: &App) -> Outcome {
    let page = app.page();
    app.open("/assistant?as=basic").await?;
    page.wait("document.querySelector('.top') && !document.querySelector('.assistant-toggle, #assistant-drawer, .assistant-tab')","Assistant hidden").await?;
    app.fits("assistant-off").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        reach(&app).await?;
        the_earlier_conversation(&app).await?;
        the_conversation_is_deleted(&app).await?;
        a_question_and_a_proposal(&app).await?;
        a_reader_proposes_nothing(&app).await?;
        off_on_a_basic_server(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn assistant_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn assistant_on_a_desktop() {
    run(DESKTOP).await;
}
