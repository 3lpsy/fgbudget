//! Money moved inside the month: between categories, onto an overspent one, held for the next
//! month; then the months either side.
use fgbudget_e2e::{Outcome, same};

use super::steps::{no_sheet, open_named};
use super::{Journey, sync};

async fn settled(journey: &Journey, month: &str) -> Outcome {
    no_sheet(&journey.app).await?;
    sync::month(&journey.app, &journey.reader, month).await
}

/// 25 goes from Food to Concerts, and Dining out, 65 overspent, is covered.
pub async fn moves(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    open_named(app, "Food").await?;
    app.fits("category-sheet").await?;
    page.press("Move money out").await?;
    page.wait("document.querySelector('#move-amount')", "the move sheet")
        .await?;
    app.pick("#move-to", "conc", "Concerts (50)").await?;
    page.edit("#move-amount", "25").await?;
    app.fits("move-money").await?;
    page.press("Move").await?;
    page.see("Moved 25.00").await?;
    settled(journey, &journey.month).await?;

    page.press("Cover Dining out").await?;
    page.see("Cover Dining out").await?;
    app.fits("cover").await?;
    page.press("Move").await?;
    page.see("Moved 65.00").await?;
    settled(journey, &journey.month).await?;
    page.wait("!document.querySelector('.tr.hot')", "nothing is overspent")
        .await
}

/// 300 of what is left to budget waits for next month, where it arrives.
pub async fn hold(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    let before = app.text_of("#to-budget").await?;
    page.click("#to-budget").await?;
    page.edit("#hold-amount", "300").await?;
    app.fits("hold").await?;
    page.press("Hold for next month").await?;
    page.see("Holding 300 for").await?;
    settled(journey, &journey.month).await?;
    let after = app.text_of("#to-budget").await?;
    same(before != after, true, "to budget moved by the hold")
}

/// Next month opens with what this one left and held; this month is as it was on the way back.
pub async fn other_months(journey: &Journey) -> Outcome {
    let (app, page) = (&journey.app, journey.app.page());
    page.press("Next month").await?;
    sync::month(app, &journey.reader, &journey.next_month).await?;
    app.fits("budget-next-month").await?;
    page.press("Previous month").await?;
    sync::month(app, &journey.reader, &journey.month).await?;
    app.fits("budget-after").await
}
