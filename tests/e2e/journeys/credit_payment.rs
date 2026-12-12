//! One missing bank half and two plausible bank withdrawals in the same Inbox.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Viewport};
use serde_json::json;

const LONE: &str = "#transfer-tx-review-lone";
const AMBIGUOUS: &str = "#transfer-tx-review-ambiguous";

async fn action(app: &App, within: &str, label: &str) -> Outcome {
    let script = format!(
        "(() => {{ const row = document.querySelector({}); const target = [...(row?.querySelectorAll('button') ?? [])].find(b => b.innerText.trim() === {} && !b.disabled); if (!target) return false; target.click(); return true; }})()",
        json!(within),
        json!(label)
    );
    app.page().wait(&script, label).await
}

async fn journey(app: &App) -> Outcome {
    let page = app.page();
    app.open("/inbox?as=payments").await?;
    page.choose("#transfer-account-tx-review-lone", "acct-checking")
        .await?;
    action(app, LONE, "Categorize instead").await?;
    page.wait(
        "!document.querySelector('#transfer-account-tx-review-lone')",
        "refund can be categorized",
    )
    .await?;
    let reopen = "(() => {const card=[...document.querySelectorAll('main article.item')].find(el=>el.querySelector('.head .n')?.textContent.includes('85.00'));const b=[...(card?.querySelectorAll('button') ?? [])].find(b=>b.textContent==='Mark as transfer');if(!b)return false;b.click();return true})()";
    page.wait(reopen, "return to the payment without filing a category")
        .await?;
    page.choose("#transfer-account-tx-review-lone", "acct-checking")
        .await?;
    action(app, LONE, "Record transfer").await?;
    page.wait(
        "!document.querySelector('#transfer-tx-review-lone')",
        "the one-sided payment left Inbox",
    )
    .await?;
    let choose = format!(
        "(() => {{ const rows=document.querySelectorAll('{} .pick .rw'); if (rows.length !== 2) return false; const b=[...rows].find(b=>b.textContent.includes('Savings')); if (!b) return false;b.click();return true; }})()",
        AMBIGUOUS
    );
    page.wait(&choose, "select the savings withdrawal").await?;
    page.wait(
        "document.querySelector('#transfer-tx-review-ambiguous .acts')?.textContent.includes('Link payment')",
        "the selected match shows its payment actions",
    )
    .await?;
    app.fits("credit-payment-actions").await?;
    action(app, AMBIGUOUS, "Link payment").await?;
    page.wait(
        "!document.querySelector('#transfer-tx-review-ambiguous')",
        "both confirmed payments left Inbox",
    )
    .await?;
    page.click("nav a[href='/transactions']").await?;
    page.wait("(() => {const row=[...document.querySelectorAll('main .tx')].find(row=>row.querySelector('.c')?.textContent.includes('Credit payment') && row.querySelector('.n.a')?.textContent.includes('+123.00'));if(!row)return false; row.click();return true;})()", "the credit register row opens").await?;
    page.press("View other side").await?;
    page.wait("location.pathname.endsWith('/acct-savings') && document.querySelector('#tx-account')?.value === 'acct-savings'", "the selected savings row opens in its register").await?;
    page.press("Split apart").await?;
    page.wait("!document.querySelector('.sheet')", "undo the chosen pair")
        .await?;
    app.fits("credit-payment-register").await
}

async fn run(viewport: Viewport) {
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let result = journey(&app).await;
    app.finish(result).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn credit_payment_uses_the_chosen_register_row_on_desktop() {
    run(DESKTOP).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn credit_payment_uses_the_chosen_register_row_on_phone() {
    run(PHONE).await;
}
