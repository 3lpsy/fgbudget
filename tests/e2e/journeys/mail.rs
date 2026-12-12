//! Received mail at a phone's and a desktop's width, on the fixture's fourteen messages and
//! three rules: the summary and the state filter, search, two messages ignored and the ignore
//! undone, one deleted after a question, a message pasted and opened, several matches settled
//! by Assign, a message corrected, made into a transaction and taken back, a rule made from a
//! message and tested, the rules moved, renamed and deleted, a transaction's details and the
//! message it came from, the pages on a server with mail off, and a household that pages.
//! One document for the writes, since a page load resets the fixture.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};

const ROWS: &str = "document.querySelectorAll('.mr').length";
const RULES: &str = "document.querySelectorAll('.mrule').length";
const SHEET_BUTTON: &str = ".sheet .foot button:last-child";

/// Waits until the first match of `selector` reads exactly `text`.
async fn reads(app: &App, selector: &str, text: &str) -> Outcome {
    let (found, wanted) = (serde_json::json!(selector), serde_json::json!(text));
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
    let (said, act) = (serde_json::json!(text), serde_json::json!(action));
    let script = format!(
        "(() => {{ const t = [...document.querySelectorAll('.toast')].find(e => e.textContent.includes({said})); if (!t) return false; if ({act} === null) return true; const b = t.querySelector('.act'); if (!b || b.textContent !== {act}) return false; b.click(); return true; }})()"
    );
    app.page()
        .wait(&script, &format!("the toast says {text:?}"))
        .await
}

/// Presses the row of the message whose subject is `subject`: it opens the message, or
/// selects it while rows are selected.
async fn row(app: &App, subject: &str) -> Outcome {
    let subject = serde_json::json!(subject);
    let script = format!(
        "(() => {{ const r = [...document.querySelectorAll('.mr')].find(e => e.querySelector('.msub')?.textContent === {subject}); if (!r) return false; r.click(); return true; }})()"
    );
    app.page().wait(&script, &format!("press {subject}")).await
}

async fn open(app: &App, subject: &str) -> Outcome {
    row(app, subject).await?;
    reads(app, "#mail-subject", subject).await
}

async fn back_to_the_list(app: &App) -> Outcome {
    app.page().press("All mail").await?;
    app.page()
        .wait(
            "document.querySelector('#mail-attention')",
            "back on the list",
        )
        .await
}

/// Through the sidebar on a desktop, through More on a phone: listed, since mail is on.
async fn reach(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    if app.is_phone() {
        page.click(".tabs a[href='/more']").await?;
        page.click(".more a[href='/mail']").await?;
    } else {
        page.click(".side .nav a[href='/mail']").await?;
    }
    page.wait("document.querySelector('#mail-attention')", "the summary")
        .await
}

/// What waits for a person comes first; All lists every message and search narrows it.
async fn the_summary_and_the_list(app: &App) -> Outcome {
    let page = app.page();
    reads(app, "#mail-attention", "6").await?;
    reads(app, "#mail-address", "home@inbox.example.test").await?;
    count(app, ROWS, 6, "six messages wait").await?;
    reads(app, "#mail-count", "6 messages").await?;
    app.fits("mail").await?;
    page.choose("#mail-filter", "").await?;
    count(app, ROWS, 14, "every message").await?;
    app.fits("mail-all").await?;
    page.edit("#mail-search", "parcelbay").await?;
    count(app, ROWS, 2, "two from Parcelbay").await?;
    app.fits("mail-search").await?;
    page.edit("#mail-search", "").await?;
    count(app, ROWS, 14, "every message again").await?;
    page.choose("#mail-filter", "attention").await?;
    count(app, ROWS, 6, "the six that wait").await
}

/// Two ignored leave the list and the toast's Undo brings them back; one is deleted after
/// the sheet asks.
async fn several_are_set_aside(app: &App) -> Outcome {
    let page = app.page();
    page.press("Select").await?;
    row(app, "Receipt from Copper Kettle Cafe").await?;
    row(app, "Your prescription is ready for pickup").await?;
    reads(app, "#mail-sel-count", "2 selected").await?;
    app.fits("mail-select").await?;
    page.press("Ignore").await?;
    toast(app, "Ignored 2 messages", None).await?;
    count(app, ROWS, 4, "four wait").await?;
    toast(app, "Ignored 2 messages", Some("Undo")).await?;
    toast(app, "Undone", None).await?;
    count(app, ROWS, 6, "six wait again").await?;
    page.press("Select").await?;
    row(app, "Your Nimbus Coffee receipt").await?;
    page.press("Delete").await?;
    page.wait(
        "document.querySelector('.sheet')?.textContent.includes('Delete 1 message?')",
        "the question",
    )
    .await?;
    app.fits("mail-delete").await?;
    page.press("Delete 1 message").await?;
    toast(app, "Deleted 1 message", None).await?;
    count(app, ROWS, 5, "five wait").await?;
    reads(app, "#mail-attention", "5").await
}

/// A pasted receipt is read at once, matched, and opened from the toast.
async fn a_message_is_pasted(app: &App) -> Outcome {
    let page = app.page();
    page.press("Paste").await?;
    page.edit("#paste-subject", "Your receipt").await?;
    page.edit("#paste-sender", "till@lanternshop.example.test")
        .await?;
    page.edit("#paste-text", "Two lamps\nTotal: 52.00").await?;
    app.fits("mail-paste").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Read: Matched", Some("Open")).await?;
    reads(app, "#mail-subject", "Your receipt").await?;
    reads(app, "#mail-state", "Matched").await?;
    page.wait(
        "document.querySelector('#mail-transaction')",
        "the matched transaction",
    )
    .await?;
    app.fits("mail-pasted").await?;
    back_to_the_list(app).await
}

/// Two transactions could be the dinner; Assign ties it to the first.
async fn several_matches_are_settled(app: &App) -> Outcome {
    let page = app.page();
    open(app, "Your Saffron Table receipt").await?;
    count(
        app,
        "document.querySelectorAll('#mail-candidates .mcand').length",
        2,
        "two",
    )
    .await?;
    app.fits("mail-message").await?;
    page.click("#mail-candidates .btn").await?;
    toast(app, "Matched", None).await?;
    reads(app, "#mail-state", "Matched").await?;
    page.wait(
        "!document.querySelector('#mail-candidates')",
        "no candidates left",
    )
    .await?;
    back_to_the_list(app).await
}

/// Correcting an unmatched order leaves it in review; only Make transaction creates a row.
/// That row can be taken back, made again, set aside from the menu, restored and run again.
async fn a_message_becomes_a_transaction(app: &App) -> Outcome {
    let page = app.page();
    open(app, "Order confirmation K-5521").await?;
    page.press("Edit what was read").await?;
    page.wait(
        "document.querySelector('#edit-merchant')?.value === 'Kestrel Outfitters' && document.querySelector('#edit-amount')?.value === '42.99'",
        "the sheet holds what was read",
    )
    .await?;
    app.fits("mail-edit").await?;
    app.choose_named("#edit-account", "Checking").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Saved", None).await?;
    reads(app, "#mail-state", "No matching transaction").await?;
    page.wait(
        "!document.querySelector('#mail-transaction')",
        "correction leaves the receipt in review",
    )
    .await?;
    page.press("Make transaction").await?;
    toast(app, "Transaction made", None).await?;
    reads(app, "#mail-state", "Created").await?;
    page.wait(
        "document.querySelector('#mail-transaction')",
        "the transaction it made",
    )
    .await?;
    app.fits("mail-made").await?;
    page.press("Undo").await?;
    toast(app, "Transaction deleted", None).await?;
    reads(app, "#mail-state", "Its transaction was undone").await?;
    page.press("Make transaction").await?;
    toast(app, "Transaction made", None).await?;
    reads(app, "#mail-state", "Created").await?;
    page.press("Undo").await?;
    toast(app, "Transaction deleted", None).await?;
    reads(app, "#mail-state", "Its transaction was undone").await?;
    page.press("More for this message").await?;
    page.wait("document.querySelector('.rmenu')", "the menu")
        .await?;
    app.fits("mail-message-menu").await?;
    page.press("Ignore").await?;
    reads(app, "#mail-state", "Ignored by a person").await?;
    toast(app, "Ignored 1 message", Some("Undo")).await?;
    reads(app, "#mail-state", "Its transaction was undone").await?;
    // Run again reads the waiting message once more and makes nothing of its own accord.
    page.press("Run again").await?;
    toast(app, "Read again", None).await?;
    page.wait(
        "document.querySelector('#mail-run-again')?.getAttribute('aria-busy') !== 'true' && !document.querySelector('#mail-transaction')",
        "the message was read again and no transaction was made",
    )
    .await?;
    app.fits("mail-run-again").await
}

/// Make a rule starts from the sender and the subject; the test says it takes the message.
async fn a_rule_is_made_from_a_message(app: &App) -> Outcome {
    let page = app.page();
    page.press("Make a rule").await?;
    page.wait(
        "document.querySelector('#rule-value-0')?.value === 'orders@kestrel.example.test' && document.querySelector('#rule-value-1')?.value === 'Order confirmation K-5521'",
        "the sender and the subject",
    )
    .await?;
    page.choose("#rule-test-message", "mail-kestrel").await?;
    page.press("Test").await?;
    page.wait(
        "document.querySelector('#rule-test-result')?.textContent.includes('It takes this message.')",
        "the rule takes it",
    )
    .await?;
    app.fits("mail-rule-new").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Rule added", None).await?;
    back_to_the_list(app).await
}

/// The texts of the rules in their order.
const ORDER: &str =
    "[...document.querySelectorAll('.mrule .mrb .p')].map(e => e.textContent).join('|')";

/// Rules move a place from their menu, are renamed with the pencil and deleted after the row
/// asks.
async fn the_rules_are_ordered(app: &App) -> Outcome {
    let page = app.page();
    page.press("More for received mail").await?;
    page.press("Mail rules").await?;
    reads(app, "#rules-count", "4 rules").await?;
    count(app, RULES, 4, "four rules").await?;
    app.fits("mail-rules").await?;
    page.press("More for Vet invoices").await?;
    app.fits("mail-rules-menu").await?;
    page.press("Move up").await?;
    page.wait(
        &format!("{ORDER}.startsWith('Newsletters|Vet invoices|Bramble Books on the card')"),
        "the vet rule moves up",
    )
    .await?;
    page.press("Edit Newsletters").await?;
    page.wait(
        "document.querySelector('#rule-name')?.value === 'Newsletters'",
        "its name",
    )
    .await?;
    app.fits("mail-rule-edit").await?;
    page.edit("#rule-name", "Weekly newsletters").await?;
    page.click(SHEET_BUTTON).await?;
    toast(app, "Rule saved", None).await?;
    page.press("More for Weekly newsletters").await?;
    page.press("Delete").await?;
    page.wait("document.querySelector('.rw.confirm')", "the question")
        .await?;
    app.fits("mail-rule-delete").await?;
    page.click(".rw.confirm .btn.dan").await?;
    toast(app, "Rule deleted", None).await?;
    count(app, RULES, 3, "three rules").await
}

/// The transaction the Bramble Books rule made is marked, keeps its details, and leads to
/// its message.
async fn a_transaction_keeps_its_details(app: &App) -> Outcome {
    let page = app.page();
    let row = "[...document.querySelectorAll('main#content button.tx')].find(r => r.querySelector('.p')?.textContent.trim() === 'Bramble Books' && [...r.querySelectorAll('.tag')].some(t => t.textContent === 'From mail'))";
    app.open("/transactions").await?;
    page.wait(
        &format!("(() => {{ const r = {row}; if (!r) return false; r.click(); return true; }})()"),
        "open the marked Bramble Books row",
    )
    .await?;
    page.wait(
        "document.querySelector('#transaction-details')?.value.includes('Order 7731')",
        "its details",
    )
    .await?;
    app.fits("mail-details").await?;
    page.edit("#transaction-details", "A gift for Robin")
        .await?;
    page.press("Save details").await?;
    toast(app, "Details saved", None).await?;
    page.press("Received mail").await?;
    reads(app, "#mail-subject", "Bramble Books order 7731").await
}

/// With mail off the navigation leaves it out and both pages say so plainly.
async fn off_on_a_basic_server(app: &App) -> Outcome {
    let page = app.page();
    app.open("/mail?as=basic").await?;
    page.wait("document.querySelector('#mail-off')", "the off note")
        .await?;
    app.fits("mail-off").await?;
    app.open("/mail/rules?as=basic").await?;
    page.wait("document.querySelector('#mail-off')", "the rules' off note")
        .await?;
    if app.is_phone() {
        app.open("/more?as=basic").await?;
        page.see("Settings").await?;
    }
    page.wait(
        "!document.querySelector(\".side .nav a[href='/mail'], .more a[href='/mail']\")",
        "no way to received mail",
    )
    .await
}

/// Fifty messages first; reaching the end lists fifty more. Every rule is listed at once.
async fn a_large_household_pages(app: &App) -> Outcome {
    let page = app.page();
    app.open("/mail?as=large").await?;
    reads(app, "#mail-count", "The first 50").await?;
    count(app, ROWS, 50, "fifty messages").await?;
    app.fits("mail-large").await?;
    page.evaluate("document.querySelector('#mail-count').scrollIntoView()")
        .await?;
    count(app, ROWS, 100, "a hundred messages").await?;
    reads(app, "#mail-count", "The first 100").await?;
    app.open("/mail/rules?as=large").await?;
    reads(app, "#rules-count", "63 rules").await?;
    count(app, RULES, 63, "every rule").await?;
    app.fits("mail-rules-large").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = async {
        reach(&app).await?;
        the_summary_and_the_list(&app).await?;
        several_are_set_aside(&app).await?;
        a_message_is_pasted(&app).await?;
        several_matches_are_settled(&app).await?;
        a_message_becomes_a_transaction(&app).await?;
        a_rule_is_made_from_a_message(&app).await?;
        the_rules_are_ordered(&app).await?;
        a_transaction_keeps_its_details(&app).await?;
        off_on_a_basic_server(&app).await?;
        a_large_household_pages(&app).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn received_mail_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn received_mail_on_a_desktop() {
    run(DESKTOP).await;
}
