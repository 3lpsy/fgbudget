//! One category group's page on the real backend, at a phone's and a desktop's width.
//! Another client makes a group with two categories and three transactions; the page is
//! opened by its address and shows the figures, the categories, the transactions and their
//! total; the group is renamed, stepped up, and a category is opened from its table.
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

/// `YYYY-MM-DD` on the browser's clock.
async fn today(app: &App) -> Outcome<String> {
    let script = "(() => { const d = new Date(); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0'); })()";
    app.page().text(script).await
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap_or_default().to_owned()
}

/// The names of the expense groups as a fresh GET lists them, in order.
async fn stored_groups(reader: &Reader) -> Outcome<Vec<String>> {
    let groups = reader.get("/category-groups").await?;
    let groups = groups.as_array().cloned().unwrap_or_default();
    let expense = groups.iter().filter(|group| group["is_income"] == false);
    let name = |group: &Value| group["name"].as_str().unwrap_or_default().to_owned();
    Ok(expense.map(name).collect())
}

/// Signs the owner in and names the first budget.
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
        .await
}

/// What another client makes: the group, its two categories and their ids.
struct Made {
    group: String,
    dining: String,
}

/// Another client makes Outings with Dining and Fuel, and enters two purchases in Dining
/// and one in Fuel.
async fn make(app: &App, reader: &Reader) -> Outcome<Made> {
    let group = reader.post("/category-groups", json!({"name": "Outings"}));
    let group = id(&group.await?);
    let category = |name: &str| json!({"group_id": group, "name": name});
    let dining = id(&reader.post("/categories", category("Dining")).await?);
    let fuel = id(&reader.post("/categories", category("Fuel")).await?);
    let account =
        json!({"name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0});
    let checking = reader.post("/accounts", account).await?;
    let day = today(app).await?;
    for (payee, category, amount) in [
        ("Saffron Table", &dining, -2500),
        ("Lantern Cafe", &dining, -1200),
        ("Northwind Fuel", &fuel, -4000),
    ] {
        let data = json!({
            "date": day, "account_id": checking["id"], "payee_name": payee, "category_id": category,
            "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null, "splits": [],
        });
        reader.post("/transactions", data).await?;
    }
    Ok(Made { group, dining })
}

/// The page by its address: the month's figures, the two categories, the three
/// transactions and their total.
async fn open(app: &App, token: &str, made: &Made) -> Outcome {
    let page = app.page();
    let path = format!("/categories/groups/{}#token={token}", made.group);
    page.load(
        &path,
        "document.querySelector('.app .cattl')?.textContent.includes('Outings')",
    )
    .await?;
    page.wait(
        "document.querySelector('#cgroup-spent')?.textContent.trim() === '$77'",
        "what the group spent this month",
    )
    .await?;
    page.wait(
        "document.querySelector('#cgroup-budget')?.textContent.trim() === '$0' && document.querySelector('#cgroup-balance')?.textContent.trim().endsWith('$77')",
        "what it was given and what is left",
    )
    .await?;
    page.wait(
        "JSON.stringify([...document.querySelectorAll('#cgroup-categories .gpr .name')].map(e => e.textContent.trim()).sort()) === '[\"Dining\",\"Fuel\"]'",
        "its two categories",
    )
    .await?;
    page.wait(
        "document.querySelectorAll('main#content .txs button.tx').length === 3",
        "its three transactions",
    )
    .await?;
    page.see("Northwind Fuel").await?;
    page.wait(
        "[...document.querySelectorAll('main#content .sec .n')].some(e => e.textContent.startsWith('3 transactions, ') && e.textContent.endsWith('77.00'))",
        "the count and the sum of the list",
    )
    .await?;
    app.fits("category-group").await
}

/// Outings becomes Trips through Edit group, on the page and on the server.
async fn rename(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    page.press("Edit group").await?;
    page.edit("#group-name", "Trips").await?;
    app.fits("category-group-edit").await?;
    confirm(app, "Save").await?;
    page.see("Renamed").await?;
    no_sheet(app).await?;
    page.wait(
        "document.querySelector('.cattl')?.textContent.includes('Trips')",
        "the new name heads the page",
    )
    .await?;
    let groups = stored_groups(reader).await?;
    ensure(
        groups.last().map(String::as_str) == Some("Trips"),
        &format!("the server lists {groups:?}"),
    )
}

/// Trips goes one step up among the expense groups, as the server then lists them.
async fn step_up(app: &App, reader: &Reader) -> Outcome {
    let page = app.page();
    let before = stored_groups(reader).await?;
    ensure(
        before.len() >= 2,
        &format!("a step needs two groups, the server lists {before:?}"),
    )?;
    page.press("Move Trips up").await?;
    page.see("Moved").await?;
    let mut expected = before.clone();
    let last = expected.len() - 1;
    expected.swap(last - 1, last);
    let after = stored_groups(reader).await?;
    ensure(
        after == expected,
        &format!("the server lists {after:?} after {before:?}"),
    )?;
    // It is last no longer, so it can step down again.
    page.wait(
        "document.querySelector('#cgroup-down') && !document.querySelector('#cgroup-down').disabled",
        "a step down opens",
    )
    .await
}

/// A category's name in the table leads to that category's page.
async fn open_category(app: &App, made: &Made) -> Outcome {
    let page = app.page();
    page.evaluate("[...document.querySelectorAll('#cgroup-categories .gpr a.nm')].find(a => a.textContent.includes('Dining')).click()")
        .await?;
    page.wait(
        &format!(
            "location.pathname === {} && document.querySelector('.cattl')?.textContent.includes('Dining')",
            json!(format!("/categories/{}", made.dining))
        ),
        "the category's page",
    )
    .await?;
    page.wait(
        "document.querySelectorAll('main#content .txs button.tx').length === 2",
        "the category's two transactions",
    )
    .await
}

async fn run(viewport: Viewport) {
    let Some((app, reader, token)) = App::start_live(viewport).await else {
        return;
    };
    let outcome = async {
        household(&app, &token).await?;
        let made = make(&app, &reader).await?;
        open(&app, &token, &made).await?;
        rename(&app, &reader).await?;
        step_up(&app, &reader).await?;
        open_category(&app, &made).await
    }
    .await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_category_group_shown_renamed_and_moved_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_category_group_shown_renamed_and_moved_on_a_desktop() {
    run(DESKTOP).await;
}
