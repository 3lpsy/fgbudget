//! The Categories page's side of fgbudget's own API through the real router: moving categories
//! and groups, how much each category is used, its history, its group's and its payees, and
//! what a filtered list of transactions adds up to.

use std::sync::Arc;

use crate::support::TestApp;
use crate::support::api::{HOME, find, household, keys};
use axum::http::{Method, StatusCode};
use chrono::{Datelike, Days, Months, NaiveDate, Utc};
use fgbudget_activity::{Activity, jobs};
use fgbudget_handlers::Observe;
use fgbudget_orm::declared_row::{Kind, Model};
use fgbudget_queries::save_declared_row;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;
const MISSING: StatusCode = StatusCode::NOT_FOUND;

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

fn first_of_month() -> NaiveDate {
    today().with_day(1).unwrap()
}

fn day(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn month(date: NaiveDate) -> String {
    date.format("%Y-%m").to_string()
}

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn made(app: &TestApp, token: &str, path: &str, data: Value) -> String {
    id(&app.api_made(path, token, data).await)
}

async fn category(app: &TestApp, token: &str, group: &str, name: &str) -> String {
    let data = json!({"group_id": group, "name": name});
    made(app, token, "/categories", data).await
}

/// A transaction as the UI enters one.
fn entry(account: &str, date: NaiveDate, payee: &str, category: &str, amount: i64) -> Value {
    json!({
        "date": day(date), "account_id": account, "payee_name": payee, "category_id": category,
        "amount": amount, "notes": "", "cleared": false, "transfer_account_id": null,
        "splits": [],
    })
}

/// The ids of a group's categories, in the order the groups list them.
async fn order(app: &TestApp, token: &str, group: &str) -> Vec<String> {
    let groups = app.api_get("/category-groups", token).await;
    let categories = find(&groups, "id", group)["categories"].clone();
    categories.as_array().unwrap().iter().map(id).collect()
}

/// Those of `ours` among every group, in the order the list shows them.
async fn shown(app: &TestApp, token: &str, ours: &[String]) -> Vec<String> {
    let groups = app.api_get("/category-groups", token).await;
    let ids = groups.as_array().unwrap().iter().map(id);
    ids.filter(|id| ours.contains(id)).collect()
}

/// The budget's one income group and its first category.
async fn income(app: &TestApp, token: &str) -> (String, String) {
    let groups = app.api_get("/category-groups", token).await;
    let mut all = groups.as_array().unwrap().iter();
    let group = all.find(|group| group["is_income"] == true).unwrap();
    (id(group), id(&group["categories"][0]))
}

/// What the tests below read: two categories of one group and an account with their spending.
struct Ledger {
    group: String,
    dining: String,
    fuel: String,
    checking: String,
    market: String,
    cafe: String,
}

/// This month: Corner Market twice, one transaction without a payee, Pump Stop, and a Lantern
/// Cafe split across both categories. Last month: Corner Market once. One more, deleted.
async fn ledger(app: &TestApp, token: &str) -> Ledger {
    let group = made(app, token, "/category-groups", json!({"name": "Outings"})).await;
    let dining = category(app, token, &group, "Dining").await;
    let fuel = category(app, token, &group, "Fuel").await;
    let account = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let checking = made(app, token, "/accounts", account).await;
    let last_month = first_of_month() - Months::new(1);
    let entries = [
        entry(&checking, today(), "Corner Market", &dining, -1200),
        entry(&checking, today(), "Corner Market", &dining, -800),
        entry(&checking, last_month, "Corner Market", &dining, -5000),
        entry(&checking, today(), "", &dining, -100),
        entry(&checking, today(), "Pump Stop", &fuel, -2500),
    ];
    for data in entries {
        app.api_made("/transactions", token, data).await;
    }
    let split = json!({
        "date": day(today()), "account_id": checking, "payee_name": "Lantern Cafe",
        "category_id": null, "amount": -1000, "notes": "", "cleared": false,
        "transfer_account_id": null,
        "splits": [
            {"category_id": dining, "amount": -700, "notes": ""},
            {"category_id": fuel, "amount": -300, "notes": ""},
        ],
    });
    app.api_made("/transactions", token, split).await;
    let gone = entry(&checking, today(), "Corner Market", &dining, -999);
    let gone = made(app, token, "/transactions", gone).await;
    let path = format!("/transactions/{gone}");
    app.api_ok(Method::DELETE, &path, token, None).await;
    let payees = app.api_get("/payees", token).await;
    Ledger {
        market: id(find(&payees, "name", "Corner Market")),
        cafe: id(find(&payees, "name", "Lantern Cafe")),
        group,
        dining,
        fuel,
        checking,
    }
}

#[tokio::test]
async fn categories_page_a_category_moves_within_and_between_groups_of_its_kind() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let trips = made(&app, &token, "/category-groups", json!({"name": "Trips"})).await;
    let home = made(&app, &token, "/category-groups", json!({"name": "Home"})).await;
    let flights = category(&app, &token, &trips, "Flights").await;
    let trains = category(&app, &token, &trips, "Trains").await;
    let rent = category(&app, &token, &home, "Rent").await;
    let (flights, trains, rent) = (flights.as_str(), trains.as_str(), rent.as_str());
    let post = Method::POST;
    let path = format!("/categories/{flights}/move");

    let before = Some(json!({"group_id": home, "before_id": rent}));
    let done = app.api_ok(post.clone(), &path, &token, before).await;
    assert!(done.is_null(), "category move answers nothing");
    assert_eq!(order(&app, &token, &home).await, [flights, rent]);
    assert_eq!(order(&app, &token, &trips).await, [trains]);
    let groups = app.api_get("/category-groups", &token).await;
    let moved = find(&find(&groups, "id", &home)["categories"], "id", flights);
    assert_eq!(moved["group_id"], home.as_str());

    // Without `before_id` it goes last, and within its own group it only changes place.
    let last = Some(json!({"group_id": trips}));
    app.api_ok(post.clone(), &path, &token, last).await;
    assert_eq!(order(&app, &token, &trips).await, [trains, flights]);
    let first = Some(json!({"group_id": trips, "before_id": trains}));
    app.api_ok(post.clone(), &path, &token, first).await;
    assert_eq!(order(&app, &token, &trips).await, [flights, trains]);
    let null = Some(json!({"group_id": trips, "before_id": null}));
    app.api_ok(post.clone(), &path, &token, null).await;
    assert_eq!(order(&app, &token, &trips).await, [trains, flights]);

    let (income_group, income_category) = income(&app, &token).await;
    let refusals = [
        ("other kind", json!({"group_id": income_group}), BAD),
        (
            "before itself",
            json!({"group_id": trips, "before_id": flights}),
            BAD,
        ),
        (
            "before a stranger",
            json!({"group_id": trips, "before_id": rent}),
            BAD,
        ),
        ("blank group", json!({"group_id": ""}), BAD),
        (
            "unknown field",
            json!({"group_id": trips, "position": 1}),
            BAD,
        ),
        (
            "unknown group",
            json!({"group_id": "no-such-group"}),
            MISSING,
        ),
    ];
    for (case, data, status) in refusals {
        let reply = app.api(post.clone(), &path, Some(&token), Some(data)).await;
        assert_eq!(reply.status, status, "category move {case}: {}", reply.body);
    }
    let nowhere = Some(json!({"group_id": trips}));
    let unknown = "/categories/no-such/move";
    app.api_refused(post.clone(), unknown, &token, nowhere, MISSING)
        .await;
    let path = format!("/categories/{income_category}/move");
    let spend = Some(json!({"group_id": trips}));
    let refused = app.api_refused(post, &path, &token, spend, BAD).await;
    assert_eq!(refused, "invalid", "an income category stays income");
    assert_eq!(order(&app, &token, &trips).await, [trains, flights]);
}

#[tokio::test]
async fn categories_page_an_expense_group_moves_and_the_income_group_keeps_its_place() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let mut ours = Vec::new();
    for name in ["Alpha", "Bravo", "Charlie"] {
        let data = json!({"name": name});
        ours.push(made(&app, &token, "/category-groups", data).await);
    }
    let [alpha, bravo, charlie] = [ours[0].as_str(), ours[1].as_str(), ours[2].as_str()];
    assert_eq!(shown(&app, &token, &ours).await, [alpha, bravo, charlie]);
    let post = Method::POST;
    let path = format!("/category-groups/{charlie}/move");

    let first = Some(json!({"before_id": alpha}));
    let done = app.api_ok(post.clone(), &path, &token, first).await;
    assert!(done.is_null(), "group move answers nothing");
    assert_eq!(shown(&app, &token, &ours).await, [charlie, alpha, bravo]);
    let between = Some(json!({"before_id": bravo}));
    app.api_ok(post.clone(), &path, &token, between).await;
    assert_eq!(shown(&app, &token, &ours).await, [alpha, charlie, bravo]);
    app.api_ok(post.clone(), &path, &token, Some(json!({})))
        .await;
    assert_eq!(shown(&app, &token, &ours).await, [alpha, bravo, charlie]);
    let alpha_path = format!("/category-groups/{alpha}/move");
    let null = Some(json!({"before_id": null}));
    app.api_ok(post.clone(), &alpha_path, &token, null).await;
    assert_eq!(shown(&app, &token, &ours).await, [bravo, charlie, alpha]);

    let (income_group, _) = income(&app, &token).await;
    let refusals = [
        ("before income", json!({"before_id": income_group}), BAD),
        ("before itself", json!({"before_id": charlie}), BAD),
        ("unknown field", json!({"group_id": alpha}), BAD),
        (
            "before nothing",
            json!({"before_id": "no-such-group"}),
            MISSING,
        ),
    ];
    for (case, data, status) in refusals {
        let reply = app.api(post.clone(), &path, Some(&token), Some(data)).await;
        assert_eq!(reply.status, status, "group move {case}: {}", reply.body);
    }
    let income_path = format!("/category-groups/{income_group}/move");
    let moved = Some(json!({"before_id": alpha}));
    let refused = app.api_refused(post.clone(), &income_path, &token, moved, BAD);
    assert_eq!(refused.await, "invalid", "the income group keeps its place");
    let nowhere = "/category-groups/no-such-group/move";
    app.api_refused(post, nowhere, &token, Some(json!({})), MISSING)
        .await;
    assert_eq!(shown(&app, &token, &ours).await, [bravo, charlie, alpha]);
}

#[tokio::test]
async fn categories_page_usage_counts_each_category_and_marks_what_is_declared() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let ledger = ledger(&app, &token).await;
    let this = month(first_of_month());
    let path = format!("/category-usage?month={this}");

    let usage = app.api_get(&path, &token).await;
    let shape = [
        "categories",
        "declared_group_ids",
        "diverged_group_ids",
        "month",
    ];
    assert_eq!(keys(&usage), shape);
    assert_eq!(usage["month"], this.as_str());
    assert_eq!(usage["declared_group_ids"], json!([]));
    let dining = json!({
        "category_id": ledger.dining, "month_count": 4, "total_count": 5, "declared": false,
        "diverged": false,
    });
    let used = find(&usage["categories"], "category_id", &ledger.dining);
    assert_eq!(used, &dining, "usage of dining");
    let fuel = json!({
        "category_id": ledger.fuel, "month_count": 2, "total_count": 2, "declared": false,
        "diverged": false,
    });
    let used = find(&usage["categories"], "category_id", &ledger.fuel);
    assert_eq!(used, &fuel, "usage of fuel");

    // Every live category is there, in the groups' order, with zeros where nothing was spent.
    let groups = app.api_get("/category-groups", &token).await;
    let categories = groups.as_array().unwrap().iter();
    let categories = categories.flat_map(|group| group["categories"].as_array().unwrap());
    let listed: Vec<&Value> = categories.map(|category| &category["id"]).collect();
    let used = usage["categories"].as_array().unwrap();
    let ids: Vec<&Value> = used.iter().map(|c| &c["category_id"]).collect();
    assert_eq!(ids, listed, "usage order");
    let unused = used.iter().filter(|c| c["total_count"] == 0);
    assert_eq!(unused.count(), listed.len() - 2, "usage zeros");

    // The total is what the list shows for the category, the split once.
    let list = format!("/transactions?category_id={}&size=500", ledger.dining);
    let page = app.api_get(&list, &token).await;
    assert_eq!(page["items"].as_array().unwrap().len(), 5, "usage list");
    let earlier = month(first_of_month() - Months::new(1));
    let before = format!("/category-usage?month={earlier}");
    let before = app.api_get(&before, &token).await;
    let dining = find(&before["categories"], "category_id", &ledger.dining);
    assert_eq!(dining["month_count"], 1, "usage last month");
    assert_eq!(dining["total_count"], 5, "usage last month in all");

    let get = Method::GET;
    let none = app.api_refused(get.clone(), "/category-usage", &token, None, BAD);
    assert_eq!(none.await, "parsing", "usage needs a month");
    let odd = "/category-usage?month=2026-13";
    let odd = app.api_refused(get.clone(), odd, &token, None, BAD);
    assert_eq!(odd.await, "invalid", "usage month");
    let extra = format!("{path}&year=2026");
    app.api_refused(get, &extra, &token, None, BAD).await;

    // A record alone marks nothing: only a server that applies declared budgets says so.
    // The category's record holds another name than it has now; the group's holds none.
    let mut dining = Model::new(HOME, Kind::Category, "dining", &ledger.dining);
    dining.applied_name = Some("Declared dining".to_owned());
    save_declared_row(&app.db, dining).await.unwrap();
    let outings = Model::new(HOME, Kind::Group, "outings", &ledger.group);
    save_declared_row(&app.db, outings).await.unwrap();
    let usage = app.api_get(&path, &token).await;
    assert_eq!(usage["declared_group_ids"], json!([]), "not declaring");
    let dining = find(&usage["categories"], "category_id", &ledger.dining);
    assert_eq!(dining["declared"], false, "not declaring");
    assert_eq!(dining["diverged"], false, "not declaring");

    let activity = Activity::default();
    activity.declare(jobs::DECLARED, true);
    app.set_observe(Observe {
        activity: Arc::new(activity),
        ..Observe::default()
    });
    let usage = app.api_get(&path, &token).await;
    let groups = json!([ledger.group]);
    assert_eq!(usage["declared_group_ids"], groups, "declaring");
    assert_eq!(
        usage["diverged_group_ids"],
        json!([]),
        "a group as declared"
    );
    let dining = find(&usage["categories"], "category_id", &ledger.dining);
    assert_eq!(dining["declared"], true, "declaring");
    assert_eq!(dining["diverged"], true, "a name a person changed");
    let fuel = find(&usage["categories"], "category_id", &ledger.fuel);
    assert_eq!(fuel["declared"], false, "declaring, not this one");
    assert_eq!(fuel["diverged"], false, "declaring, not this one");
}

#[tokio::test]
async fn categories_page_history_is_one_category_month_by_month_both_positive() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let ledger = ledger(&app, &token).await;
    let dining = ledger.dining.as_str();
    let this = first_of_month();
    let back = |months: u32| month(this - Months::new(months));
    let cell = format!("/months/{}/categories/{dining}", back(0));
    let budgeted = Some(json!({"budgeted": 5000}));
    app.api_ok(Method::PATCH, &cell, &token, budgeted).await;
    let history = |category: &str, from: String, to: String| {
        format!("/categories/{category}/history?from={from}&to={to}")
    };

    let path = history(dining, back(1), back(0));
    let points = app.api_get(&path, &token).await;
    let expected = json!([
        {"month": back(1), "budgeted": 0, "spent": 5000},
        {"month": back(0), "budgeted": 5000, "spent": 2800},
    ]);
    assert_eq!(points, expected, "history of an expense category");

    // The budget begins three months before its first transaction; earlier months are left out.
    let long = history(dining, back(12), back(0));
    let long = app.api_get(&long, &token).await;
    let months = long.as_array().unwrap().iter();
    let months: Vec<&str> = months.map(|p| p["month"].as_str().unwrap()).collect();
    let kept: Vec<String> = (0..=4).rev().map(back).collect();
    assert_eq!(months, kept, "history months");
    let ancient = history(dining, back(20), back(10));
    let ancient = app.api_get(&ancient, &token).await;
    assert_eq!(ancient, json!([]), "history before the budget");

    // An income category has no plan: what it received reads as spent, positive.
    let (_, salary) = income(&app, &token).await;
    let paid = entry(&ledger.checking, today(), "Employer", &salary, 9000);
    app.api_made("/transactions", &token, paid).await;
    let received = history(salary.as_str(), back(0), back(0));
    let received = app.api_get(&received, &token).await;
    let expected = json!([{"month": back(0), "budgeted": 0, "spent": 9000}]);
    assert_eq!(received, expected, "history of an income category");

    let get = Method::GET;
    let unknown = history("no-such-category", back(1), back(0));
    let unknown = app.api_refused(get.clone(), &unknown, &token, None, MISSING);
    assert_eq!(unknown.await, "exists", "history of nothing");
    let far = month(this + Months::new(25));
    let refusals = [
        ("backwards", history(dining, back(0), back(1))),
        ("too long", history(dining, back(24), back(0))),
        ("too far", history(dining, back(0), far)),
        ("not a month", history(dining, "2026".to_owned(), back(0))),
        ("no bounds", format!("/categories/{dining}/history")),
        ("unknown parameter", format!("{path}&size=3")),
    ];
    for (case, path) in refusals {
        let reply = app.api(get.clone(), &path, Some(&token), None).await;
        assert_eq!(reply.status, BAD, "history {case}: {}", reply.body);
    }
}

#[tokio::test]
async fn categories_page_top_payees_rank_a_categorys_rows_by_what_they_add_up_to() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let ledger = ledger(&app, &token).await;
    let base = format!("/categories/{}/top-payees", ledger.dining);
    let market = |count: u32, amount: i64| {
        json!({
            "payee_id": ledger.market, "payee_name": "Corner Market", "count": count,
            "amount": amount,
        })
    };
    let cafe = json!({
        "payee_id": ledger.cafe, "payee_name": "Lantern Cafe", "count": 1, "amount": -700,
    });
    let nobody = json!({"payee_id": null, "payee_name": "", "count": 1, "amount": -100});

    let all = app.api_get(&base, &token).await;
    let expected = json!([market(3, -7000), cafe, nobody]);
    assert_eq!(all, expected, "top payees in all");
    let this = first_of_month();
    let since = format!("{base}?from={}", day(this));
    let since = app.api_get(&since, &token).await;
    let expected = json!([market(2, -2000), cafe, nobody]);
    assert_eq!(since, expected, "top payees this month");
    let until = format!("{base}?to={}", day(this - Days::new(1)));
    let until = app.api_get(&until, &token).await;
    assert_eq!(until, json!([market(1, -5000)]), "top payees before");
    let tomorrow = day(today() + Days::new(1));
    let later = format!("{base}?from={tomorrow}&to={tomorrow}");
    let later = app.api_get(&later, &token).await;
    assert_eq!(later, json!([]), "top payees later");

    // A transfer that leaves the budget is spending, named by the account it goes to.
    let account = json!({
        "name": "Brokerage", "kind": "investment", "on_budget": false, "starting_balance": 0,
    });
    let brokerage = made(&app, &token, "/accounts", account).await;
    let mut moved = entry(&ledger.checking, today(), "", &ledger.dining, -400);
    moved["transfer_account_id"] = json!(brokerage);
    app.api_made("/transactions", &token, moved).await;
    let all = app.api_get(&base, &token).await;
    let names = all.as_array().unwrap().iter();
    let names: Vec<&str> = names
        .map(|payee| payee["payee_name"].as_str().unwrap())
        .collect();
    let ranked = ["Corner Market", "Lantern Cafe", "Brokerage", ""];
    assert_eq!(names, ranked, "top payees with a transfer");
    let transfer = find(&all, "payee_name", "Brokerage");
    assert_eq!(transfer["count"], 1, "top transfer count");
    assert_eq!(transfer["amount"], -400, "top transfer amount");
    assert!(transfer["payee_id"].is_string(), "top transfer: {transfer}");

    let get = Method::GET;
    let unknown = "/categories/no-such-category/top-payees";
    let unknown = app.api_refused(get.clone(), unknown, &token, None, MISSING);
    assert_eq!(unknown.await, "exists", "top payees of nothing");
    let (now, before) = (day(today()), day(this - Days::new(1)));
    let refusals = [
        ("not a date", format!("{base}?from=2026-11")),
        ("backwards", format!("{base}?from={now}&to={before}")),
        ("unknown parameter", format!("{base}?size=3")),
    ];
    for (case, path) in refusals {
        let reply = app.api(get.clone(), &path, Some(&token), None).await;
        assert_eq!(reply.status, BAD, "top payees {case}: {}", reply.body);
    }
}

#[tokio::test]
async fn categories_page_a_summary_counts_the_list_and_adds_only_the_parts_that_match() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let ledger = ledger(&app, &token).await;
    let (dining, fuel) = (&ledger.dining, &ledger.fuel);
    let (market, cafe) = (&ledger.market, &ledger.cafe);
    let this = day(first_of_month());
    let cases: [(&str, String, usize, i64); 11] = [
        ("everything", String::new(), 6, -10600),
        (
            "an account",
            format!("account_id={}", ledger.checking),
            6,
            -10600,
        ),
        ("dining", format!("category_id={dining}"), 5, -7800),
        ("fuel", format!("category_id={fuel}"), 2, -2800),
        ("a payee", format!("payee_id={market}"), 3, -7000),
        ("the payee of a split", format!("payee_id={cafe}"), 1, -1000),
        (
            "a part of a split",
            format!("category_id={dining}&payee_id={cafe}"),
            1,
            -700,
        ),
        (
            "dining this month",
            format!("category_id={dining}&from={this}"),
            4,
            -2800,
        ),
        ("a search", "search=corner".to_owned(), 3, -7000),
        ("uncleared", "uncleared=true".to_owned(), 6, -10600),
        ("uncategorized", "uncategorized=true".to_owned(), 0, 0),
    ];
    for (case, query, count, amount) in cases {
        let path = format!("/transactions/summary?{query}");
        let summary = app.api_get(&path, &token).await;
        let expected = json!({"count": count, "amount": amount});
        assert_eq!(summary, expected, "summary of {case}");
        // The count is the list's own, over all its pages.
        let list = format!("/transactions?size=500&{query}");
        let page = app.api_get(&list, &token).await;
        let listed = page["items"].as_array().unwrap().len();
        assert_eq!(listed, count, "summary of {case} against the list");
    }

    // The list takes a payee as it takes a category: a split is listed whole.
    let list = format!("/transactions?payee_id={cafe}");
    let page = app.api_get(&list, &token).await;
    let parts = page["items"][0]["splits"].as_array().unwrap();
    assert_eq!(parts.len(), 2, "a split listed by its payee");
    assert_eq!(page["items"][0]["amount"], -1000);

    let get = Method::GET;
    for (case, query) in [
        ("a page size", "size=5"),
        ("a cursor", "after=20261116~0~1~x"),
        ("an unknown parameter", "sum=true"),
    ] {
        let path = format!("/transactions/summary?{query}");
        let refused = app.api_refused(get.clone(), &path, &token, None, BAD);
        assert_eq!(refused.await, "parsing", "summary with {case}");
    }
    let odd = "/transactions/summary?from=yesterday";
    let odd = app.api_refused(get.clone(), odd, &token, None, BAD);
    assert_eq!(odd.await, "invalid", "summary date");
    let blank = "/transactions/summary?payee_id=";
    app.api_refused(get, blank, &token, None, BAD).await;
}

#[tokio::test]
async fn categories_page_a_group_history_adds_up_the_histories_of_its_categories() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let ledger = ledger(&app, &token).await;
    let group = ledger.group.as_str();
    let this = first_of_month();
    let back = |months: u32| month(this - Months::new(months));
    for (category, budgeted) in [(&ledger.dining, 5000), (&ledger.fuel, 4000)] {
        let cell = format!("/months/{}/categories/{category}", back(0));
        let budgeted = Some(json!({"budgeted": budgeted}));
        app.api_ok(Method::PATCH, &cell, &token, budgeted).await;
    }
    let history = |kind: &str, id: &str, from: String, to: String| {
        format!("/{kind}/{id}/history?from={from}&to={to}")
    };

    let path = history("category-groups", group, back(1), back(0));
    let points = app.api_get(&path, &token).await;
    let expected = json!([
        {"month": back(1), "budgeted": 0, "spent": 5000},
        {"month": back(0), "budgeted": 9000, "spent": 5600},
    ]);
    assert_eq!(points, expected, "group history of an expense group");
    for (index, point) in points.as_array().unwrap().iter().enumerate() {
        let mut summed = (0, 0);
        for category in [&ledger.dining, &ledger.fuel] {
            let one = history("categories", category.as_str(), back(1), back(0));
            let one = app.api_get(&one, &token).await;
            let (budgeted, spent) = (&one[index]["budgeted"], &one[index]["spent"]);
            summed.0 += budgeted.as_i64().unwrap();
            summed.1 += spent.as_i64().unwrap();
        }
        let answered = (point["budgeted"].as_i64(), point["spent"].as_i64());
        assert_eq!(answered, (Some(summed.0), Some(summed.1)), "group sum");
    }

    // The same months as a category's: none before the budget began.
    let long = history("category-groups", group, back(12), back(0));
    let long = app.api_get(&long, &token).await;
    assert_eq!(long.as_array().unwrap().len(), 5, "group history months");
    let ancient = history("category-groups", group, back(20), back(10));
    let ancient = app.api_get(&ancient, &token).await;
    assert_eq!(ancient, json!([]), "group history before the budget");

    // The income group has no plan: what its categories received reads as spent.
    let (income_group, salary) = income(&app, &token).await;
    let paid = entry(&ledger.checking, today(), "Employer", &salary, 9000);
    app.api_made("/transactions", &token, paid).await;
    let received = history("category-groups", income_group.as_str(), back(0), back(0));
    let received = app.api_get(&received, &token).await;
    let expected = json!([{"month": back(0), "budgeted": 0, "spent": 9000}]);
    assert_eq!(received, expected, "group history of the income group");

    // A group without categories reads as zeros.
    let empty = made(&app, &token, "/category-groups", json!({"name": "Empty"})).await;
    let empty = history("category-groups", empty.as_str(), back(0), back(0));
    let empty = app.api_get(&empty, &token).await;
    let expected = json!([{"month": back(0), "budgeted": 0, "spent": 0}]);
    assert_eq!(empty, expected, "group history of an empty group");

    let get = Method::GET;
    let unknown = history("category-groups", "no-such-group", back(1), back(0));
    let unknown = app.api_refused(get.clone(), &unknown, &token, None, MISSING);
    assert_eq!(unknown.await, "exists", "group history of nothing");
    // A category is not a group.
    let category = history("category-groups", ledger.dining.as_str(), back(1), back(0));
    app.api_refused(get.clone(), &category, &token, None, MISSING)
        .await;
    let far = month(this + Months::new(25));
    let refusals = [
        (
            "backwards",
            history("category-groups", group, back(0), back(1)),
        ),
        (
            "too long",
            history("category-groups", group, back(24), back(0)),
        ),
        ("too far", history("category-groups", group, back(0), far)),
        (
            "not a month",
            history("category-groups", group, "2026".to_owned(), back(0)),
        ),
        ("no bounds", format!("/category-groups/{group}/history")),
        ("unknown parameter", format!("{path}&size=3")),
    ];
    for (case, path) in refusals {
        let reply = app.api(get.clone(), &path, Some(&token), None).await;
        assert_eq!(reply.status, BAD, "group history {case}: {}", reply.body);
    }
}

#[tokio::test]
async fn categories_page_a_group_narrows_the_list_and_its_summary_to_its_categories() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let ledger = ledger(&app, &token).await;
    let (group, dining, cafe) = (&ledger.group, &ledger.dining, &ledger.cafe);
    // One more group with one transaction, which the first group's list leaves out.
    let other = made(&app, &token, "/category-groups", json!({"name": "Home"})).await;
    let rent = category(&app, &token, &other, "Rent").await;
    let paid = entry(&ledger.checking, today(), "Landlord", &rent, -90000);
    app.api_made("/transactions", &token, paid).await;
    let this = day(first_of_month());
    let cases: [(&str, String, usize, i64); 7] = [
        ("everything", String::new(), 7, -100_600),
        ("the group", format!("category_group_id={group}"), 6, -10600),
        ("the other", format!("category_group_id={other}"), 1, -90000),
        (
            "the group and one category",
            format!("category_group_id={group}&category_id={dining}"),
            5,
            -7800,
        ),
        (
            "the group and another's category",
            format!("category_group_id={group}&category_id={rent}"),
            0,
            0,
        ),
        (
            "the group and the payee of a split",
            format!("category_group_id={group}&payee_id={cafe}"),
            1,
            -1000,
        ),
        (
            "the group this month",
            format!("category_group_id={group}&from={this}"),
            5,
            -5600,
        ),
    ];
    for (case, query, count, amount) in cases {
        let path = format!("/transactions/summary?{query}");
        let summary = app.api_get(&path, &token).await;
        let expected = json!({"count": count, "amount": amount});
        assert_eq!(summary, expected, "group summary of {case}");
        let list = format!("/transactions?size=500&{query}");
        let page = app.api_get(&list, &token).await;
        let listed = page["items"].as_array().unwrap().len();
        assert_eq!(listed, count, "group summary of {case} against the list");
    }

    // An unknown group lists nothing, as an unknown category does; a blank one is refused.
    let unknown = "/transactions/summary?category_group_id=no-such-group";
    let unknown = app.api_get(unknown, &token).await;
    assert_eq!(unknown, json!({"count": 0, "amount": 0}), "unknown group");
    let unknown = "/transactions?category_group_id=no-such-group";
    let unknown = app.api_get(unknown, &token).await;
    assert_eq!(unknown["items"], json!([]), "unknown group listed");
    let get = Method::GET;
    for path in [
        "/transactions/summary?category_group_id=",
        "/transactions?category_group_id=",
    ] {
        app.api_refused(get.clone(), path, &token, None, BAD).await;
    }
}
