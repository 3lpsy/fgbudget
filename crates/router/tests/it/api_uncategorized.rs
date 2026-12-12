//! The Uncategorized pseudo category through the real router: counted in what a month and a
//! report say was spent, handed to a real category when a row is filed, never written to the
//! budget file, and its name kept from stored categories and groups.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, find, household, keys};
use crate::support::budget::{Downloaded, NODE_A, envelope, sync_request};
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Months, NaiveDate, Utc};
use fgbudget_actual_orm::{category, category_group, category_mapping};
use sea_orm::{EntityTrait, QueryOrder};
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const PSEUDO: &str = "fgbudget:uncategorized";

fn first_of_month() -> NaiveDate {
    Utc::now().date_naive().with_day(1).unwrap()
}

fn month_text(date: NaiveDate) -> String {
    date.format("%Y-%m").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn account(app: &TestApp, token: &str, name: &str) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

/// A transaction as the UI enters one, on the first of a month so it is in no other.
fn entry(day: NaiveDate, account: &str, category: Option<&str>, amount: i64) -> Value {
    json!({
        "date": day.format("%Y-%m-%d").to_string(), "account_id": account,
        "payee_name": "Fernhill Market", "category_id": category, "amount": amount,
        "notes": "", "cleared": false, "transfer_account_id": null, "splits": [],
    })
}

async fn month_view(app: &TestApp, token: &str, day: NaiveDate) -> Value {
    app.api_get(&format!("/months/{}", month_text(day)), token)
        .await
}

/// The first expense group of this month and its first category: their ids.
async fn first_category(app: &TestApp, token: &str) -> (String, String) {
    let view = month_view(app, token, first_of_month()).await;
    let group = &view["groups"][0];
    (id(group), id(&group["categories"][0]))
}

fn figure(view: &Value, name: &str) -> i64 {
    view["summary"][name].as_i64().unwrap()
}

/// What every expense group of a month spent, added up: an Actual client's total.
fn spent_in_groups(view: &Value) -> i64 {
    let groups = view["groups"].as_array().unwrap();
    groups
        .iter()
        .map(|group| group["spent"].as_i64().unwrap())
        .sum()
}

#[tokio::test]
async fn uncategorized_spending_is_in_the_totals_and_moves_to_a_category_when_filed() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking").await;
    let (group, food) = first_category(&app, &token).await;
    let today = first_of_month();
    let made = |data: Value| app.api_made("/transactions", &token, data);
    made(entry(today, &checking, Some(&food), -500)).await;
    let open = id(&made(entry(today, &checking, None, -1200)).await);
    made(entry(today, &checking, None, 700)).await;
    let mut split = entry(today, &checking, None, -9000);
    split["splits"] = json!([
        {"category_id": food, "amount": -6000, "notes": ""},
        {"category_id": null, "amount": -3000, "notes": ""},
    ]);
    made(split).await;

    let view = month_view(&app, &token, today).await;
    assert_eq!(
        keys(&view),
        [
            "goal",
            "groups",
            "income",
            "month",
            "summary",
            "uncategorized"
        ]
    );
    // The open row and the split's open part; the inflow stands beside them, in no total.
    let expected = json!({
        "id": PSEUDO, "name": "Uncategorized", "pseudo": true, "spent": -4200, "count": 2,
        "received": 700, "received_count": 1, "previous_spent": 0, "average_spent": 0,
    });
    assert_eq!(view["uncategorized"], expected);
    assert_eq!(spent_in_groups(&view), -6500);
    assert_eq!(figure(&view, "total_spent"), -10700);
    assert_eq!(figure(&view, "total_income"), 0);
    let (to_budget, balance) = (figure(&view, "to_budget"), figure(&view, "total_balance"));
    // No balance and no to budget counts it: both are what an Actual client shows.
    assert_eq!(balance, -6500);

    let month = month_text(today);
    let report = format!("/reports/spending?from={month}&to={month}");
    let shown = app.api_get(&report, &token).await;
    assert_eq!(
        shown["plan"],
        json!([{"month": month, "budgeted": 0, "spent": 10700}])
    );
    let pseudo = json!({
        "category_id": PSEUDO, "category_name": "Uncategorized", "group_name": "",
        "spent": [4200], "pseudo": true,
    });
    assert_eq!(*find(&shown["categories"], "category_id", PSEUDO), pseudo);
    let real = find(&shown["categories"], "category_id", &food);
    assert_eq!(
        keys(real),
        ["category_id", "category_name", "group_name", "spent"]
    );

    // The pseudo id answers where a category's does, and the list behind it adds up its rows:
    // the two outflows and the inflow, a split by its open part only.
    let history = format!("/categories/{PSEUDO}/history?from={month}&to={month}");
    let history = app.api_get(&history, &token).await;
    assert_eq!(
        history,
        json!([{"month": month, "budgeted": 0, "spent": 4200}])
    );
    let payees = format!("/categories/{PSEUDO}/top-payees");
    let payees = app.api_get(&payees, &token).await;
    assert!(payees.to_string().contains("Fernhill Market"), "{payees}");
    let total = |field: &str| -> i64 {
        let rows = payees.as_array().unwrap().iter();
        rows.map(|row| row[field].as_i64().unwrap()).sum()
    };
    assert_eq!((total("count"), total("amount")), (2, -4200));
    let summary = app.api_get("/transactions/summary?uncategorized=true", &token);
    assert_eq!(summary.await, json!({"count": 3, "amount": -3500}));

    // Filed, the row leaves the pseudo category for the real one: the total stays.
    let path = format!("/transactions/{open}");
    let filed = entry(today, &checking, Some(&food), -1200);
    app.api_ok(Method::PUT, &path, &token, Some(filed)).await;
    let view = month_view(&app, &token, today).await;
    assert_eq!(view["uncategorized"]["spent"], -3000);
    assert_eq!(view["uncategorized"]["count"], 1);
    assert_eq!(figure(&view, "total_spent"), -10700);
    let row = find(&view["groups"], "id", &group);
    assert_eq!(find(&row["categories"], "id", &food)["spent"], -7700);
    assert_eq!(figure(&view, "total_balance"), balance - 1200);
    assert_eq!(figure(&view, "to_budget"), to_budget);
    let shown = app.api_get(&report, &token).await;
    assert_eq!(shown["plan"][0]["spent"], 10700);
    assert_eq!(
        find(&shown["categories"], "category_id", PSEUDO)["spent"],
        json!([3000])
    );
}

#[tokio::test]
async fn uncategorized_rows_of_a_past_month_change_later_months_only_once_filed() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking").await;
    let (_, food) = first_category(&app, &token).await;
    let this_month = first_of_month();
    let last_month = this_month - Months::new(1);
    let open = entry(last_month, &checking, None, -800);
    let open = id(&app.api_made("/transactions", &token, open).await);

    let before = month_view(&app, &token, this_month).await;
    assert_eq!(before["uncategorized"]["spent"], 0);
    assert_eq!(before["uncategorized"]["previous_spent"], -800);
    // The budget begins three months before its first transaction: four months to average.
    assert_eq!(before["uncategorized"]["average_spent"], -200);
    assert_eq!(figure(&before, "last_month_overspent"), 0);
    let earlier = month_view(&app, &token, last_month).await;
    assert_eq!(figure(&earlier, "total_spent"), -800);
    assert_eq!(figure(&earlier, "total_balance"), 0);

    // Filed, it overspends its category last month, which this month's to budget pays for.
    let path = format!("/transactions/{open}");
    let filed = entry(last_month, &checking, Some(&food), -800);
    app.api_ok(Method::PUT, &path, &token, Some(filed)).await;
    let after = month_view(&app, &token, this_month).await;
    assert_eq!(after["uncategorized"]["previous_spent"], 0);
    assert_eq!(figure(&after, "last_month_overspent"), -800);
    assert_eq!(
        figure(&after, "to_budget"),
        figure(&before, "to_budget") - 800
    );
    let earlier = month_view(&app, &token, last_month).await;
    assert_eq!(figure(&earlier, "total_spent"), -800);
    assert_eq!(figure(&earlier, "total_balance"), -800);
}

/// The category tables of the file a client would download, and how long its log is.
async fn stored(app: &TestApp, token: &str) -> (Vec<category::Model>, Vec<String>, u64, u64) {
    let file = Downloaded::open(&app.download(token, HOME).await.body).await;
    let categories = category::Entity::find().order_by_asc(category::Column::Id);
    let categories = categories.all(&file.db).await.unwrap();
    let groups = category_group::Entity::find().order_by_asc(category_group::Column::Id);
    let groups = groups.all(&file.db).await.unwrap();
    let groups = groups.into_iter().map(|group| group.id).collect();
    let mappings = category_mapping::Entity::find().all(&file.db).await;
    (
        categories,
        groups,
        mappings.unwrap().len() as u64,
        file.logged().await,
    )
}

#[tokio::test]
async fn uncategorized_is_computed_and_never_written_to_the_file_or_its_log() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token, "Checking").await;
    let today = first_of_month();
    let open = entry(today, &checking, None, -1200);
    app.api_made("/transactions", &token, open).await;
    let before = stored(&app, &token).await;

    let month = month_text(today);
    let view = month_view(&app, &token, today).await;
    assert_eq!(view["uncategorized"]["spent"], -1200);
    let report = format!("/reports/spending?from={month}&to={month}");
    let report = app.api_get(&report, &token).await;
    assert_eq!(report["categories"][0]["category_id"], PSEUDO);

    // Reading it wrote no row and no message, so a client syncs and computes as before.
    let after = stored(&app, &token).await;
    assert_eq!(after, before);
    let is_pseudo =
        |row: &category::Model| row.id == PSEUDO || row.name.as_deref() == Some("Uncategorized");
    assert!(!after.0.iter().any(is_pseudo));
    let listed = app.api_get("/category-groups", &token).await;
    assert!(!listed.to_string().contains(PSEUDO), "{listed}");
}

#[tokio::test]
async fn uncategorized_is_a_name_no_category_or_group_may_take() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, sync_group) = app.uploaded(&token, HOME).await;
    let (group, food) = first_category(&app, &token).await;
    let (post, patch) = (Method::POST, Method::PATCH);
    for name in ["Uncategorized", "  uncategorized ", "UNCATEGORISED"] {
        let data = Some(json!({"group_id": group, "name": name}));
        app.api_refused(post.clone(), "/categories", &token, data, BAD)
            .await;
        let data = Some(json!({"name": name}));
        app.api_refused(post.clone(), "/category-groups", &token, data.clone(), BAD)
            .await;
        let path = format!("/categories/{food}");
        app.api_refused(patch.clone(), &path, &token, data.clone(), BAD)
            .await;
        let path = format!("/category-groups/{group}");
        app.api_refused(patch.clone(), &path, &token, data, BAD)
            .await;
    }
    let near = json!({"group_id": group, "name": "Uncategorized fees"});
    app.api_made("/categories", &token, near).await;

    // An Actual client can still write one. It is listed as it is and keeps its name until a
    // person gives it another; the pseudo category stays apart from it, by id and flag.
    let theirs = "cat-from-a-client";
    let columns = [
        ("name", "S:Uncategorized".to_owned()),
        ("cat_group", format!("S:{group}")),
        ("is_income", "N:0".to_owned()),
        ("sort_order", "N:1".to_owned()),
        ("hidden", "N:0".to_owned()),
    ];
    let now = Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let at = |counter: usize| format!("{now}-{counter:04X}-{NODE_A}");
    let mut messages: Vec<_> = columns
        .iter()
        .enumerate()
        .map(|(index, (column, value))| envelope(&at(index), "categories", theirs, column, value))
        .collect();
    let mapped = format!("S:{theirs}");
    messages.push(envelope(
        &at(9),
        "category_mapping",
        theirs,
        "transferId",
        &mapped,
    ));
    app.synced(&token, &sync_request(HOME, &sync_group, messages))
        .await;
    let view = month_view(&app, &token, first_of_month()).await;
    let row = find(&view["groups"], "id", &group);
    assert_eq!(
        find(&row["categories"], "id", theirs)["name"],
        "Uncategorized"
    );
    assert_eq!(view["uncategorized"]["id"], PSEUDO);

    // Its people are told once, however often the month is read, and not again once they
    // put the notice away.
    let told = |feed: Value| -> Vec<(i64, i64)> {
        let notices = feed.as_array().unwrap().iter();
        let about = notices.filter(|notice| notice["code"] == "reserved-category-name");
        let row = |notice: &Value| {
            (
                notice["id"].as_i64().unwrap(),
                notice["count"].as_i64().unwrap(),
            )
        };
        about.map(row).collect()
    };
    month_view(&app, &token, first_of_month()).await;
    let filed = told(app.api_get("/notices", &token).await);
    assert_eq!(filed.len(), 1, "{filed:?}");
    assert_eq!(filed[0].1, 1);
    let dismiss = format!("/notices/{}/dismiss", filed[0].0);
    app.api_ok(post.clone(), &dismiss, &token, None).await;
    month_view(&app, &token, first_of_month()).await;
    assert!(told(app.api_get("/notices", &token).await).is_empty());

    let path = format!("/categories/{theirs}");
    let hide = Some(json!({"name": "Uncategorized", "hidden": true}));
    app.api_ok(patch.clone(), &path, &token, hide).await;
    let recase = Some(json!({"name": "uncategorized"}));
    app.api_refused(patch.clone(), &path, &token, recase, BAD)
        .await;
    let rename = Some(json!({"name": "Leftovers"}));
    app.api_ok(patch, &path, &token, rename).await;
}
