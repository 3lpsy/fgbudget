//! The words the journey is told in: go somewhere, fill a sheet, press, and wait for the toast.
use fgbudget_e2e::{App, Outcome};
use serde_json::json;

/// Follows the app's own navigation, so nothing reloads: a phone keeps the rarer pages
/// behind More.
pub async fn go(app: &App, path: &str) -> Outcome {
    let page = app.page();
    let link = format!(
        "[...document.querySelectorAll('nav a, main#content a')].find(a => a.getAttribute('href') === {} && a.getBoundingClientRect().width)",
        json!(path)
    );
    let is_shown = page.evaluate(&format!("!!({link})")).await?;
    if is_shown != true {
        page.click("nav a[href='/more']").await?;
    }
    page.wait(
        &format!("(() => {{ const a = {link}; if (!a) return false; a.click(); return true; }})()"),
        &format!("go to {path}"),
    )
    .await?;
    page.wait(
        &format!(
            "location.pathname === {} && document.querySelector('main#content > *')",
            json!(path)
        ),
        &format!("{path} shows"),
    )
    .await
}

pub async fn no_sheet(app: &App) -> Outcome {
    app.page()
        .wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

/// Types an amount on the transaction sheet's number pad.
pub async fn pad(app: &App, keys: &str) -> Outcome {
    for key in keys.chars() {
        app.page().evaluate(&format!("[...document.querySelectorAll('.pad button')].find(b => b.textContent.trim() === '{key}').click()")).await?;
    }
    Ok(())
}

/// Opens the transaction sheet on a new transaction of one kind.
pub async fn new_transaction(app: &App, kind: &str, amount: &str) -> Outcome {
    let page = app.page();
    page.press("Add transaction").await?;
    page.wait("document.querySelector('.sheet .pad')", "the number pad")
        .await?;
    if kind != "Expense" {
        page.press(kind).await?;
    }
    pad(app, amount).await
}

/// Opens the row of a payee in the list for editing.
pub async fn open_row(app: &App, payee: &str) -> Outcome {
    let script = format!(
        "(() => {{ const r = [...document.querySelectorAll('main#content button.tx')].find(r => r.querySelector('.p').textContent.trim() === {}); if (!r) return false; r.click(); return true; }})()",
        json!(payee)
    );
    app.page().wait(&script, &format!("open {payee}")).await?;
    app.page()
        .wait("document.querySelector('.sheet .pad')", "the edit sheet")
        .await
}

/// Edits the budgeted cell of a category in place and commits it with Enter.
pub async fn budget(app: &App, category: &str, amount: &str) -> Outcome {
    let page = app.page();
    let cell = format!(
        "(() => {{ const b = [...document.querySelectorAll('button.bud')].find(b => b.getAttribute('aria-label').startsWith({})); if (!b) return false; b.click(); return true; }})()",
        json!(format!("Budgeted for {category}:"))
    );
    page.wait(&cell, &format!("edit what {category} is given"))
        .await?;
    page.edit(".tr.sel input", amount).await?;
    page.evaluate("document.querySelector('.tr.sel input').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }))").await?;
    page.wait("!document.querySelector('.tr.sel')", "the cell closes")
        .await
}

/// Opens the sheet of a category or a group by its name in the table.
pub async fn open_named(app: &App, name: &str) -> Outcome {
    let script = format!(
        "(() => {{ const b = [...document.querySelectorAll('[role=table] button.name')].find(b => b.textContent.trim() === {}); if (!b) return false; b.click(); return true; }})()",
        json!(name)
    );
    app.page().wait(&script, &format!("open {name}")).await?;
    app.page()
        .wait("document.querySelector('.sheet')", "its sheet")
        .await
}
