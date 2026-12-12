//! Transactions: plain ones, a split and a transfer, then an edit, a new category and a delete.
use fgbudget_e2e::Outcome;

use super::steps::{go, new_transaction, no_sheet, open_row, pad};
use super::{Journey, sync};

async fn listed(journey: &Journey) -> Outcome {
    no_sheet(&journey.app).await?;
    sync::transactions(&journey.app, &journey.reader, "").await
}

/// Five transactions: two at shops, a split, a transfer to Savings and one with no category.
pub async fn add(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    go(app, "/transactions").await?;
    sync::transactions(app, &journey.reader, "").await?;

    new_transaction(app, "Expense", "42.5").await?;
    page.edit("#tx-payee", "Fernhill Market").await?;
    app.pick("#tx-category", "foo", "Food").await?;
    app.fits("transaction-add").await?;
    page.press("Add").await?;
    page.see("Added \u{2212}42.50").await?;
    listed(journey).await?;

    new_transaction(app, "Expense", "60").await?;
    page.edit("#tx-payee", "Corner Greengrocer").await?;
    app.pick("#tx-category", "foo", "Food").await?;
    page.press("Split").await?;
    page.edit("#split-amount-0", "40").await?;
    app.pick("#split-category-1", "out", "Dining out").await?;
    page.edit("#split-amount-1", "20").await?;
    page.wait(
        "document.querySelector('#split-status')?.textContent === 'Adds up'",
        "the parts add up",
    )
    .await?;
    app.fits("transaction-split").await?;
    page.press("Add").await?;
    listed(journey).await?;
    page.see("Split in 2: Food, Dining out").await?;

    new_transaction(app, "Transfer", "200").await?;
    app.choose_named("#tx-to-account", "Savings").await?;
    app.fits("transaction-transfer").await?;
    page.press("Add").await?;
    listed(journey).await?;
    page.see("Transfer to Savings").await?;

    new_transaction(app, "Expense", "130").await?;
    page.edit("#tx-payee", "Lantern Cafe").await?;
    app.pick("#tx-category", "din", "Dining out").await?;
    page.press("Add").await?;
    listed(journey).await?;

    new_transaction(app, "Expense", "15").await?;
    page.edit("#tx-payee", "Lantern Caffe").await?;
    page.press("Add").await?;
    listed(journey).await?;
    page.wait(
        "document.querySelector('button.tx .c.todo')",
        "one needs a category",
    )
    .await?;
    app.fits("transactions").await
}

/// One amount is corrected, one transaction gets its category, one is entered and deleted.
pub async fn change(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    open_row(app, "Fernhill Market").await?;
    for _ in 0..6 {
        page.press("Delete the last digit").await?;
    }
    pad(app, "45").await?;
    app.fits("transaction-edit").await?;
    page.press("Save").await?;
    page.see("Saved \u{2212}45.00").await?;
    listed(journey).await?;

    open_row(app, "Lantern Caffe").await?;
    app.pick("#tx-category", "din", "Dining out").await?;
    page.press("Save").await?;
    listed(journey).await?;
    page.wait(
        "!document.querySelector('button.tx .c.todo')",
        "nothing needs a category",
    )
    .await?;

    new_transaction(app, "Expense", "9.99").await?;
    page.edit("#tx-payee", "Entered twice").await?;
    page.press("Add").await?;
    listed(journey).await?;
    open_row(app, "Entered twice").await?;
    page.press("Delete transaction").await?;
    page.press("Delete for good").await?;
    page.see("Transaction deleted").await?;
    listed(journey).await?;

    // The same list narrowed to one account, and the month the spending landed in.
    go(app, "/accounts").await?;
    sync::accounts(app, &journey.reader).await?;
    go(app, "/").await?;
    sync::month(app, &journey.reader, &journey.month).await
}
