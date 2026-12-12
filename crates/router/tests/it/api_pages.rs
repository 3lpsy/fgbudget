//! The budget's lists read by cursor through the real router: pages of two come to the whole
//! list in its order, a row made between two reads is neither repeated nor hides another,
//! and a size or cursor the server never offered is refused. Every name is invented.

use crate::support::TestApp;
use crate::support::api::household;
use crate::support::pages::{column, items_of, next_of, page_path};
use axum::http::{Method, StatusCode};
use chrono::Utc;
use serde_json::{Value, json};

const BAD: StatusCode = StatusCode::BAD_REQUEST;

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn payee(app: &TestApp, token: &str, name: &str) -> String {
    id(&app
        .api_made("/payees", token, json!({ "name": name }))
        .await)
}

async fn account(app: &TestApp, token: &str) -> String {
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

async fn category(app: &TestApp, token: &str, name: &str) -> String {
    let group = json!({ "name": format!("{name} group") });
    let group = id(&app.api_made("/category-groups", token, group).await);
    let data = json!({"group_id": group, "name": name});
    id(&app.api_made("/categories", token, data).await)
}

async fn spend(app: &TestApp, token: &str, account: &str, payee: &str, amount: i64) {
    let data = json!({
        "date": Utc::now().date_naive().to_string(), "account_id": account,
        "payee_name": payee, "category_id": null, "amount": amount, "notes": "",
        "cleared": false, "transfer_account_id": null, "splits": [],
    });
    app.api_made("/transactions", token, data).await;
}

async fn whole(app: &TestApp, token: &str, path: &str) -> Vec<Value> {
    app.api_get(path, token).await.as_array().unwrap().clone()
}

#[tokio::test]
async fn pages_of_payees_come_to_the_whole_list_with_each_payees_usage() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token).await;
    for name in [
        "delta Deli",
        "Alder Bakery",
        "charlie's",
        "Bravo Books",
        "alder cafe",
    ] {
        payee(&app, &token, name).await;
    }
    for amount in [-100, -200, -300] {
        spend(&app, &token, &checking, "Bravo Books", amount).await;
    }
    spend(&app, &token, &checking, "delta Deli", -400).await;

    let listed = whole(&app, &token, "/payees").await;
    let (paged, pages) = app.pages("/payees/page", &token, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));
    let names = column(&paged, "name");
    let wanted = [
        "Alder Bakery",
        "alder cafe",
        "Bravo Books",
        "charlie's",
        "delta Deli",
    ];
    assert_eq!(names, wanted);
    assert_eq!(paged[2]["transaction_count"], 3);
    assert_eq!(paged[4]["transaction_count"], 1);
    assert_eq!(paged[0]["transaction_count"], 0);
    // One page as large as the list has no next, and the default size holds it all.
    let all = app.api_get("/payees/page", &token).await;
    assert_eq!((items_of(&all), next_of(&all)), (listed.clone(), None));
    let exact = app.api_get("/payees/page?size=5", &token).await;
    assert_eq!((items_of(&exact).len(), next_of(&exact)), (5, None));

    let (found, pages) = app.pages("/payees/page?search=ALDER", &token, 1).await;
    assert_eq!(column(&found, "name"), wanted[..2]);
    assert_eq!(pages, 2);
    let (found, _) = app.pages("/payees/page?search=%20%20", &token, 5).await;
    assert_eq!(found.len(), 5);
    let (none, pages) = app.pages("/payees/page?search=zzz", &token, 2).await;
    assert_eq!((none.len(), pages), (0, 1));
    // A wildcard is looked for as itself.
    let (none, _) = app.pages("/payees/page?search=%25", &token, 2).await;
    assert!(none.is_empty());
}

#[tokio::test]
async fn pages_of_payees_sort_and_search_without_regard_to_case_or_accents() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    for name in [
        "Zebra Tea",
        "École Lumière",
        "Fjord Fish",
        "ecole maternelle",
        "Delta",
    ] {
        payee(&app, &token, name).await;
    }
    let wanted = [
        "Delta",
        "École Lumière",
        "ecole maternelle",
        "Fjord Fish",
        "Zebra Tea",
    ];
    let listed = whole(&app, &token, "/payees").await;
    assert_eq!(column(&listed, "name"), wanted, "École among the e's");
    let (paged, pages) = app.pages("/payees/page", &token, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));

    for search in ["ECOLE", "%C3%A9cole", "%C3%89cole"] {
        let path = format!("/payees/page?search={search}");
        let (found, _) = app.pages(&path, &token, 1).await;
        assert_eq!(column(&found, "name"), wanted[1..3], "{search}");
    }
    let (found, _) = app.pages("/payees/page?search=LUMIERE", &token, 2).await;
    assert_eq!(column(&found, "name"), [wanted[1]]);
}

#[tokio::test]
async fn pages_of_payees_neither_repeat_nor_skip_when_payees_are_made_between_reads() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    for name in ["Bravo", "Delta", "Foxtrot", "Hotel"] {
        payee(&app, &token, name).await;
    }
    let first = app.api_get("/payees/page?size=2", &token).await;
    assert_eq!(column(&items_of(&first), "name"), ["Bravo", "Delta"]);
    // One sorts before what was read, one inside what is left, one after it all.
    for name in ["Alpha", "Echo", "India"] {
        payee(&app, &token, name).await;
    }
    let rest = app.pages_from("/payees/page", &token, 2, next_of(&first));
    let (rest, pages) = rest.await;
    assert_eq!(column(&rest, "name"), ["Echo", "Foxtrot", "Hotel", "India"]);
    assert_eq!(pages, 2);
    // A payee renamed away from the cursor's place leaves the walk where it was.
    let delta = id(&items_of(&first)[1]);
    let renamed = json!({ "name": "Zulu" });
    app.api_ok(
        Method::PUT,
        &format!("/payees/{delta}"),
        &token,
        Some(renamed),
    )
    .await;
    let (rest, _) = app
        .pages_from("/payees/page", &token, 3, next_of(&first))
        .await;
    assert_eq!(
        column(&rest, "name"),
        ["Echo", "Foxtrot", "Hotel", "India", "Zulu"]
    );
}

#[tokio::test]
async fn pages_of_rules_come_to_the_whole_list_by_id_and_search_their_sentences() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let dining = category(&app, &token, "Dining").await;
    let mut made = Vec::new();
    for name in [
        "Lantern Cafe",
        "Fernhill Market",
        "Pelican Grocery",
        "Alder Bakery",
        "Harbor Vet",
    ] {
        let shop = payee(&app, &token, name).await;
        let data = json!({
            "match": "all",
            "conditions": [{"field": "payee", "op": "is", "value": shop}],
            "actions": [{"field": "category", "value": dining}],
        });
        made.push(id(&app.api_made("/rules", &token, data).await));
    }
    let mut listed = whole(&app, &token, "/rules").await;
    listed.sort_by_key(id);
    let (paged, pages) = app.pages("/rules/page", &token, 2).await;
    assert_eq!((&paged, pages), (&listed, 3));

    let (found, pages) = app.pages("/rules/page?search=fernhill", &token, 2).await;
    assert_eq!((found.len(), pages), (1, 1));
    assert_eq!(found[0]["summary"], "Payee is Fernhill Market");
    let (every, pages) = app.pages("/rules/page?search=DINING", &token, 2).await;
    assert_eq!((&every, pages), (&listed, 3));

    // Rules made between two reads: the walk goes on in id order with none read twice.
    let first = app.api_get("/rules/page?size=2", &token).await;
    let cursor_id = id(&items_of(&first)[1]);
    let mut later = Vec::new();
    for name in ["Quay Books", "Tidewater Gym", "Juniper Florist"] {
        let shop = payee(&app, &token, name).await;
        let data = json!({
            "match": "all",
            "conditions": [{"field": "payee", "op": "is", "value": shop}],
            "actions": [{"field": "category", "value": dining}],
        });
        later.push(id(&app.api_made("/rules", &token, data).await));
    }
    let (rest, _) = app
        .pages_from("/rules/page", &token, 2, next_of(&first))
        .await;
    let mut wanted: Vec<String> = made.iter().chain(&later).cloned().collect();
    wanted.retain(|rule| *rule > cursor_id);
    wanted.sort();
    assert_eq!(column(&rest, "id"), wanted);
    let searched = app.pages_from("/rules/page?search=payee", &token, 2, next_of(&first));
    assert_eq!(column(&searched.await.0, "id"), wanted);
}

#[tokio::test]
async fn pages_of_a_budget_refuse_a_size_or_cursor_the_server_never_offered() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let checking = account(&app, &token).await;
    for name in ["Alpha", "Bravo", "Charlie", "Delta"] {
        spend(&app, &token, &checking, name, -100).await;
    }
    for path in [
        "/payees/page",
        "/rules/page",
        "/inbox/page",
        "/bank-connections/page",
    ] {
        app.ensure_page_checks(path, &token, 501).await;
    }
    for unknown in [
        "/payees/page?page=1",
        "/rules/page?offset=2",
        "/inbox/page?kind=bills",
    ] {
        app.api_refused(Method::GET, unknown, &token, None, BAD)
            .await;
    }
    let reader = app.key(&token, true).await;
    assert_eq!(app.pages("/payees/page", &reader, 3).await.0.len(), 4);

    // The sizes are the server's settings, the same for every list.
    app.set_pages(2, 3);
    for path in ["/payees/page", "/transactions"] {
        let page = app.api_get(path, &token).await;
        assert_eq!(items_of(&page).len(), 2, "{path}");
        assert!(next_of(&page).is_some(), "{path}");
        assert_eq!(
            items_of(&app.api_get(&page_path(path, 3, None), &token).await).len(),
            3
        );
        let above = page_path(path, 4, None);
        let code = app
            .api_refused(Method::GET, &above, &token, None, BAD)
            .await;
        assert_eq!(code, "invalid", "{above}");
    }
    app.ensure_page_checks("/rules/page", &token, 4).await;
}
