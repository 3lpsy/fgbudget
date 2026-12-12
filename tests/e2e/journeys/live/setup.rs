//! From nothing to a budget with two accounts, its categories and this month's amounts.
use fgbudget_e2e::{App, Outcome};
use serde_json::json;

use super::steps::{budget, go, no_sheet};
use super::{Journey, sync};

/// The session token in the address signs the owner in; with no budget yet, the first one
/// is named and its empty month opens.
pub async fn sign_in(app: &App, token: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={token}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    fgbudget_e2e::same(
        page.text("location.hash").await?,
        String::new(),
        "the token left in the address",
    )?;
    app.fits("first-budget").await?;
    page.edit("#first-budget", "Home").await?;
    page.press("Create budget").await?;
    page.wait(
        "document.querySelector('.app #to-budget')",
        "the new budget's month",
    )
    .await
}

async fn add_account(journey: &Journey, name: &str, kind: &str, balance: &str) -> Outcome {
    let page = journey.app.page();
    page.press("Add account").await?;
    page.edit("#account-name", name).await?;
    journey.app.choose_named("#account-kind", kind).await?;
    page.edit("#account-balance", balance).await?;
    page.evaluate("[...document.querySelectorAll('.sheet .foot button')].find(b => b.textContent.trim() === 'Add account').click()").await?;
    page.see(&format!("Added {name}")).await?;
    no_sheet(&journey.app).await?;
    sync::accounts(&journey.app, &journey.reader).await
}

/// Checking with 2,500.00 and Savings with 1,000.00; the 3,500.00 is the month's to budget.
pub async fn accounts(journey: &Journey) -> Outcome {
    let app = &journey.app;
    go(app, "/accounts").await?;
    app.page().see("No accounts yet").await?;
    app.fits("accounts-empty").await?;
    add_account(journey, "Checking", "Checking", "2500").await?;
    add_account(journey, "Savings", "Savings", "1000").await?;
    app.fits("accounts").await?;
    go(app, "/").await?;
    sync::month(app, &journey.reader, &journey.month).await?;
    fgbudget_e2e::same(
        app.text_of("#to-budget").await?,
        "$3,500".into(),
        "to budget",
    )
}

/// A phone reaches a group's actions on its page, through its name in the table.
async fn group_page(app: &App, name: &str) -> Outcome {
    let script = format!(
        "(() => {{ const a = [...document.querySelectorAll('[role=table] a.name')].find(a => a.textContent.trim() === {}); if (!a) return false; a.click(); return true; }})()",
        json!(name)
    );
    app.page()
        .wait(&script, &format!("open the page of {name}"))
        .await?;
    app.page()
        .wait("document.querySelector('#cgroup-name')", "the group's page")
        .await
}

/// A group of its own with two categories, beside the ones a new budget comes with.
pub async fn categories(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    page.press("Add group").await?;
    page.edit("#new-group-name", "Fun").await?;
    page.evaluate("[...document.querySelectorAll('.sheet .foot button')].find(b => b.textContent.trim() === 'Add group').click()").await?;
    page.see("Added Fun").await?;
    no_sheet(app).await?;
    for name in ["Dining out", "Concerts"] {
        if app.is_phone() {
            group_page(app, "Fun").await?;
            page.press("New category").await?;
        } else {
            page.press("Edit group Fun").await?;
            page.wait("document.querySelector('.sheet')", "the group's sheet")
                .await?;
            page.press("Add category").await?;
        }
        page.edit("#new-cat-name", name).await?;
        page.evaluate("[...document.querySelectorAll('.sheet .foot button')].find(b => b.textContent.trim() === 'Add category').click()").await?;
        page.see(&format!("Added {name}")).await?;
        no_sheet(app).await?;
        if app.is_phone() {
            go(app, "/").await?;
            page.wait(
                "document.querySelector('[role=table] a.name')",
                "the budget again",
            )
            .await?;
        }
    }
    if app.is_phone() {
        group_page(app, "Fun").await?;
        page.press("Edit group").await?;
    } else {
        page.press("Edit group Fun").await?;
    }
    page.wait("document.querySelector('.sheet')", "the group's sheet")
        .await?;
    app.fits("group-sheet").await?;
    page.press("Cancel").await?;
    no_sheet(app).await?;
    if app.is_phone() {
        go(app, "/").await?;
        page.wait(
            "document.querySelector('[role=table] a.name')",
            "the budget again",
        )
        .await?;
    }
    sync::month(app, &journey.reader, &journey.month).await
}

/// Food 400, Dining out 100, Concerts 50 and Savings 500 leave 2,450 to budget.
pub async fn amounts(journey: &Journey) -> Outcome {
    let app = &journey.app;
    for (category, amount) in [
        ("Food", "400"),
        ("Dining out", "100"),
        ("Concerts", "50"),
        ("Savings", "500"),
    ] {
        budget(app, category, amount).await?;
        app.page()
            .see(&format!("Budgeted {amount} for {category}"))
            .await?;
        sync::month(app, &journey.reader, &journey.month).await?;
    }
    fgbudget_e2e::same(
        app.text_of("#to-budget").await?,
        "$2,450".into(),
        "to budget",
    )?;
    app.fits("budget").await
}
