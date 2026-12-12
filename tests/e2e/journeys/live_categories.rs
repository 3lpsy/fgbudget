//! The Categories page on the real backend, at a phone's and a desktop's width: a group and
//! two categories made, one renamed, moved to another group, stepped up and hidden, its page
//! with its transactions and budgeted amount, and a delete that hands its transactions on.
//! Another client enters the transactions; every step waits on the screen and a fresh GET.
use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport, ensure};
use serde_json::{Value, json};

async fn no_sheet(app: &App) -> Outcome {
    app.page()
        .wait("!document.querySelector('.sheet')", "the sheet closes")
        .await
}

/// Presses the button at the foot of the open sheet that says `label`.
async fn confirm(app: &App, label: &str) -> Outcome {
    let script = format!(
        "(() => {{ const b = [...document.querySelectorAll('.sheet .foot button')].find(b => b.textContent.trim() === {} && !b.disabled && b.getAttribute('aria-disabled') !== 'true'); if (!b) return false; b.click(); return true; }})()",
        json!(label)
    );
    app.page().wait(&script, &format!("confirm {label}")).await
}

/// The names of the categories listed under a group, in order, as an expression.
fn rows_of(group: &str) -> String {
    format!(
        "[...(document.querySelector('section.cgb[aria-label={}]')?.querySelectorAll('.cr .nmt') ?? [])].map(e => e.textContent.trim())",
        json!(group)
    )
}

async fn listed(app: &App, group: &str, names: &[&str], label: &str) -> Outcome {
    let script = format!(
        "JSON.stringify({}) === {}",
        rows_of(group),
        json!(json!(names).to_string())
    );
    app.page().wait(&script, label).await
}

/// What a fresh GET lists: each group's name with its categories' names, in order.
async fn stored(reader: &Reader) -> Outcome<Vec<(String, Vec<String>)>> {
    let groups = reader.get("/category-groups").await?;
    let name = |value: &Value| value["name"].as_str().unwrap_or_default().to_owned();
    let group = |group: &Value| {
        let categories = group["categories"].as_array().cloned().unwrap_or_default();
        (name(group), categories.iter().map(name).collect())
    };
    Ok(groups
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(group)
        .collect())
}

async fn stored_under(reader: &Reader, group: &str) -> Outcome<Vec<String>> {
    let groups = stored(reader).await?;
    let found = groups.into_iter().find(|(name, _)| name == group);
    Ok(found.map(|(_, categories)| categories).unwrap_or_default())
}

async fn id_of(reader: &Reader, category: &str) -> Outcome<Value> {
    let groups = reader.get("/category-groups").await?;
    let groups = groups.as_array().cloned().unwrap_or_default();
    let mut categories = groups
        .iter()
        .flat_map(|group| group["categories"].as_array().cloned().unwrap_or_default());
    let found = categories.find(|one| one["name"] == category);
    found
        .map(|one| one["id"].clone())
        .ok_or_else(|| format!("no category named {category}"))
}

/// `YYYY-MM-DD` on the browser's clock.
async fn today(app: &App) -> Outcome<String> {
    let script = "(() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })()";
    app.page().text(script).await
}

async fn go(app: &App, path: &str) -> Outcome {
    let page = app.page();
    let link = format!(
        "[...document.querySelectorAll('nav a, main#content a')].find(a => a.getAttribute('href') === {} && a.getBoundingClientRect().width)",
        json!(path)
    );
    if page.evaluate(&format!("!!({link})")).await? != true {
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

/// Signs the owner in, names the first budget and opens Categories from the navigation: the
/// sidebar on a desktop, More on a phone.
async fn household(app: &App, token: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={token}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Home").await?;
    page.press("Create budget").await?;
    page.wait("document.querySelector('.app #to-budget')", "the month")
        .await?;
    go(app, "/categories").await?;
    page.wait(
        "document.querySelector('section.cgb[aria-label=\"Usual Expenses\"] .cr')",
        "the list",
    )
    .await?;
    app.fits("live-categories").await
}

/// A group of its own and two categories in it: one from the page's button, with the group
/// chosen in the sheet, and one from the group's own button.
async fn make(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    page.press("New group").await?;
    page.edit("#new-group-name", "Fun").await?;
    confirm(app, "Add group").await?;
    page.see("Added Fun").await?;
    no_sheet(app).await?;
    page.press("New category").await?;
    page.edit("#new-cat-name", "Dining out").await?;
    app.choose_named("#new-cat-group", "Fun").await?;
    app.fits("live-category-new").await?;
    confirm(app, "Add category").await?;
    page.see("Added Dining out").await?;
    no_sheet(app).await?;
    page.press("New category in Fun").await?;
    page.edit("#new-cat-name", "Concerts").await?;
    confirm(app, "Add category").await?;
    page.see("Added Concerts").await?;
    no_sheet(app).await?;
    let made = stored_under(reader, "Fun").await?;
    let has_both = ["Dining out", "Concerts"]
        .iter()
        .all(|name| made.iter().any(|one| one == name));
    ensure(
        made.len() == 2 && has_both,
        &format!("the server holds {made:?} in Fun"),
    )?;
    let names: Vec<&str> = made.iter().map(String::as_str).collect();
    listed(app, "Fun", &names, "Fun lists both as the server does").await
}

/// Another client enters two purchases in Dining out and one in Concerts.
async fn spend(app: &App, reader: &Reader) -> Outcome {
    let account =
        json!({"name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0});
    let checking = reader.post("/accounts", account).await?;
    let day = today(app).await?;
    let (dining, concerts) = (
        id_of(reader, "Dining out").await?,
        id_of(reader, "Concerts").await?,
    );
    for (payee, category, amount) in [
        ("Saffron Table", &dining, -2500),
        ("Lantern Cafe", &dining, -1200),
        ("Opal Hall", &concerts, -4000),
    ] {
        let data = json!({
            "date": day, "account_id": checking["id"], "payee_name": payee, "category_id": category,
            "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null, "splits": [],
        });
        reader.post("/transactions", data).await?;
    }
    Ok(())
}

/// Dining out becomes Restaurants, moves to Usual Expenses and goes one step up there.
async fn rename_move_reorder(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    page.press("Edit Dining out").await?;
    page.edit("#cat-name", "Restaurants").await?;
    confirm(app, "Save").await?;
    page.see("Saved").await?;
    no_sheet(app).await?;
    page.wait(
        &format!("{}.includes('Restaurants')", rows_of("Fun")),
        "the new name is listed",
    )
    .await?;
    page.press("Edit Restaurants").await?;
    app.choose_named("#cat-group", "Usual Expenses").await?;
    app.fits("live-category-edit").await?;
    confirm(app, "Save").await?;
    no_sheet(app).await?;
    page.wait(
        &format!("{}.at(-1) === 'Restaurants'", rows_of("Usual Expenses")),
        "it is last in its new group",
    )
    .await?;
    let before = stored_under(reader, "Usual Expenses").await?;
    ensure(
        before.last().map(String::as_str) == Some("Restaurants"),
        &format!("the server lists {before:?}"),
    )?;
    ensure(
        stored_under(reader, "Fun").await? == ["Concerts"],
        "Fun keeps only Concerts",
    )?;

    page.press("Reorder").await?;
    app.fits("live-categories-reorder").await?;
    page.press("Move Restaurants up").await?;
    page.wait(
        &format!("{}.at(-2) === 'Restaurants'", rows_of("Usual Expenses")),
        "it went one step up",
    )
    .await?;
    let after = stored_under(reader, "Usual Expenses").await?;
    let mut expected = before.clone();
    let last = expected.len() - 1;
    expected.swap(last - 1, last);
    ensure(
        after == expected,
        &format!("the server lists {after:?} after {before:?}"),
    )?;
    page.press("Reorder").await
}

/// Concerts is hidden, leaves the list, and comes back marked behind "Show hidden".
async fn hide(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    page.press("Edit Concerts").await?;
    page.press("Hide category").await?;
    page.see("Hidden").await?;
    no_sheet(app).await?;
    page.wait(
        &format!("!{}.includes('Concerts')", rows_of("Fun")),
        "the hidden category leaves the list",
    )
    .await?;
    page.press("Show hidden (1)").await?;
    page.wait(
        "[...document.querySelectorAll('section.cgb[aria-label=\"Fun\"] .cr.off .name')].some(e => e.textContent.includes('Concerts') && e.textContent.includes('Hidden'))",
        "it is listed again, marked hidden",
    )
    .await?;
    app.fits("live-categories-hidden").await?;
    let groups = reader.get("/category-groups").await?;
    let text = groups.to_string();
    ensure(
        text.contains("\"hidden\":true"),
        "the server holds a hidden category",
    )
}

/// The category's own page: its two transactions and their total, the budgeted amount set
/// there, and the way to the Transactions list narrowed to it.
async fn detail(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    let id = id_of(reader, "Restaurants").await?;
    let path = format!("/categories/{}", id.as_str().unwrap_or_default());
    go(app, "/").await?;
    page.press("Restaurants").await?;
    let month = page.text(r#"document.querySelector('[role=table][aria-label^="Budget for "]').getAttribute('aria-label').slice(11)"#).await?;
    page.wait(
        &format!("document.querySelector('.sheet a[href={}]')", json!(path)),
        "the sheet links to the category ID",
    )
    .await?;
    page.evaluate("document.querySelector('.sheet a.link').focus()")
        .await?;
    page.press_enter().await?;
    page.wait(
        &format!(
            "document.querySelector('#category-month')?.textContent === {}",
            json!(month)
        ),
        "the selected Budget month is retained",
    )
    .await?;
    page.wait(
        "document.querySelector('.cattl')?.textContent.includes('Restaurants')",
        "the category's page",
    )
    .await?;
    page.wait(
        "document.querySelectorAll('main#content .txs button.tx').length === 2",
        "its two transactions",
    )
    .await?;
    page.see("Saffron Table").await?;
    page.wait(
        "(() => { const row = document.querySelector('.cat-ledger .tx').getBoundingClientRect(); const support = document.querySelector('.category-support').getBoundingClientRect(); return row.top < innerHeight && (innerWidth >= 1100 ? support.left >= row.right : support.top >= row.bottom); })()",
        "transactions are visible before the supporting information",
    )
    .await?;
    page.wait(
        "[...document.querySelectorAll('main#content .sec .n')].some(e => e.textContent.startsWith('2 transactions, ') && e.textContent.endsWith('37.00'))",
        "the count and the sum of the list",
    )
    .await?;
    page.press("Set amount").await?;
    page.edit("#category-budgeted", "150").await?;
    page.press("Save amount").await?;
    page.see("Budgeted amount saved").await?;
    page.wait(
        "document.querySelector('#category-budget')?.textContent.trim() === '$150'",
        "the month's budgeted amount",
    )
    .await?;
    app.fits("live-category").await?;
    page.press("View all in Transactions").await?;
    page.wait(
        &format!(
            "location.pathname === '/transactions' && location.search === {}",
            json!(format!("?category={}", id.as_str().unwrap_or_default()))
        ),
        "the transactions list, narrowed",
    )
    .await?;
    page.wait(
        "document.querySelectorAll('main#content button.tx').length === 2",
        "only the category's two",
    )
    .await?;
    app.fits("live-transactions-in-category").await
}

/// Restaurants is deleted into Food, which takes its two transactions; then Fun goes with
/// its one, which a group is only allowed with a category to take it.
async fn delete_with_transfer(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    go(app, "/categories").await?;
    page.press("Edit Restaurants").await?;
    page.press("Delete or merge category").await?;
    page.wait("document.querySelector('#remove-fate')?.textContent.startsWith('2 transactions lose their category.')", "what a plain delete does")
        .await?;
    app.pick("#remove-move-to", "foo", "Food").await?;
    page.wait("document.querySelector('#remove-fate')?.textContent.startsWith('2 transactions move to Food.')", "how many move, and where")
        .await?;
    app.fits("live-category-delete").await?;
    confirm(app, "Merge into Food").await?;
    page.see("Merged Restaurants into Food").await?;
    no_sheet(app).await?;
    page.wait(
        &format!("!{}.includes('Restaurants')", rows_of("Usual Expenses")),
        "it leaves the list",
    )
    .await?;
    page.wait(
        "[...document.querySelectorAll('.cr')].some(r => r.querySelector('.nmt').textContent.trim() === 'Food' && r.querySelector('.sub').textContent.includes('2 transactions'))",
        "Food shows the two it took",
    )
    .await?;
    let rows = reader.get("/transactions?size=50").await?;
    let rows = rows["items"].as_array().cloned().unwrap_or_default();
    let in_food = rows
        .iter()
        .filter(|row| row["category_name"] == "Food")
        .count();
    ensure(
        in_food == 2,
        &format!("the server holds {in_food} transactions in Food"),
    )?;

    page.press("Edit group Fun").await?;
    page.press("Delete group").await?;
    page.wait(
        "document.querySelector('#remove-fate')?.textContent.includes('Choose the category that takes them.') && [...document.querySelectorAll('.sheet .foot button')].at(-1).disabled",
        "a group with transactions waits for a target",
    )
    .await?;
    app.pick("#remove-move-to", "foo", "Food").await?;
    confirm(app, "Merge into Food").await?;
    page.see("Merged Fun into Food").await?;
    no_sheet(app).await?;
    page.wait(
        "!document.querySelector('section.cgb[aria-label=\"Fun\"]')",
        "the group leaves the list",
    )
    .await?;
    let groups = stored(reader).await?;
    ensure(
        groups.iter().all(|(name, _)| name != "Fun"),
        "the server still holds Fun",
    )?;
    app.fits("live-categories-after").await
}

async fn run(viewport: Viewport) {
    let Some((app, reader, token)) = App::start_live(viewport).await else {
        return;
    };
    let outcome = async {
        household(&app, &token).await?;
        make(&app, &reader).await?;
        spend(&app, &reader).await?;
        rename_move_reorder(&app, &reader).await?;
        hide(&app, &reader).await?;
        detail(&app, &reader).await?;
        delete_with_transfer(&app, &reader).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_categories_made_changed_and_deleted_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_categories_made_changed_and_deleted_on_a_desktop() {
    run(DESKTOP).await;
}
