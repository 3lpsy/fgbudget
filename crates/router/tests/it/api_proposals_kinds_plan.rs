//! The kinds of proposal that change rules, categories and what a month is budgeted, through
//! the real router: what each preview says, that creating it writes nothing, what approving
//! changes, and that its undo is one ordinary request. Every name and amount is invented.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, find};
use crate::support::budget::{rule_messages, sync_request};
use crate::support::proposals::{
    PROPOSALS, account, carried, category, change, entered, group, id, on, row, rule, snapshot,
    started, take_back, this_month,
};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

/// The ids of a group's categories, in the order the groups list them.
async fn order(app: &TestApp, token: &str, group: &str) -> Vec<String> {
    let groups = app.api_get("/category-groups", token).await;
    let categories = find(&groups, "id", group)["categories"].clone();
    categories.as_array().unwrap().iter().map(id).collect()
}

/// What a category is budgeted this month.
async fn budgeted(app: &TestApp, token: &str, group: &str, category: &str) -> Value {
    let view = app
        .api_get(&format!("/months/{}", this_month()), token)
        .await;
    let shown = find(&view["groups"], "id", group);
    find(&shown["categories"], "id", category)["budgeted"].clone()
}

#[tokio::test]
async fn proposals_create_rule_adds_the_rule_and_the_undo_deletes_it() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let outings = group(&app, &token, "Outings").await;
    let dining = category(&app, &token, &outings, "Dining").await;
    let lunch = entered(&app, &token, &checking, "Lantern Cafe", -900).await;
    let cafe = row(&app, &token, &lunch).await["payee_id"].clone();
    let cafe = cafe.as_str().unwrap();
    let before = snapshot(&app, &token).await;

    let action = json!({"type": "create_rule", "rule": rule(cafe, &dining)});
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    assert_eq!(preview["summary"], "Add a rule");
    assert_eq!(
        (&preview["affected"], &preview["skipped"]),
        (&json!(1), &json!(0))
    );
    let new = change(&made, "", "New rule");
    assert_eq!(new["label"], "When Payee is Lantern Cafe", "{new}");
    assert_eq!(
        (&new["before"], &new["after"]),
        (&json!(null), &json!("Set category Dining")),
        "{new}"
    );

    let rules = app.api_get("/rules", &token).await;
    assert_eq!(rules.as_array().unwrap().len(), 1, "{rules}");
    assert_eq!(rules[0]["summary"], "Payee is Lantern Cafe");
    assert_eq!(rules[0]["outcome"], "Set category Dining");
    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "delete_rule", "rule_id": rules[0]["id"]}),
        "undo of create_rule"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(snapshot(&app, &token).await, before, "rule deleted again");
}

#[tokio::test]
async fn proposals_update_rule_changes_the_rule_and_the_undo_puts_the_old_one_back() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let outings = group(&app, &token, "Outings").await;
    let dining = category(&app, &token, &outings, "Dining").await;
    let fuel = category(&app, &token, &outings, "Fuel").await;
    let lunch = entered(&app, &token, &checking, "Lantern Cafe", -900).await;
    let cafe = row(&app, &token, &lunch).await["payee_id"].clone();
    let cafe = cafe.as_str().unwrap();
    let old = rule(cafe, &dining);
    let stored = id(&app.api_made("/rules", &token, old.clone()).await);
    let before = snapshot(&app, &token).await;

    let action = json!({"type": "update_rule", "rule_id": stored, "rule": rule(cafe, &fuel)});
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    assert_eq!(preview["summary"], "Change a rule");
    assert_eq!(preview["affected"], 1, "{preview}");
    // Only what the rule does changes: the condition has no row.
    assert_eq!(preview["rows"].as_array().unwrap().len(), 1, "{preview}");
    let then = change(&made, &stored, "Then");
    assert_eq!(then["label"], "When Payee is Lantern Cafe", "{then}");
    assert_eq!(
        (&then["before"], &then["after"]),
        (&json!("Set category Dining"), &json!("Set category Fuel")),
        "{then}"
    );

    let rules = app.api_get("/rules", &token).await;
    assert_eq!(rules[0]["id"], stored.as_str());
    assert_eq!(rules[0]["outcome"], "Set category Fuel");
    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "restore_rule", "rule_id": stored, "rule": old}),
        "undo of update_rule"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(snapshot(&app, &token).await, before, "old rule back");
}

#[tokio::test]
async fn proposals_delete_rule_removes_the_rule_and_the_undo_makes_it_again() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let outings = group(&app, &token, "Outings").await;
    let dining = category(&app, &token, &outings, "Dining").await;
    let lunch = entered(&app, &token, &checking, "Lantern Cafe", -900).await;
    let cafe = row(&app, &token, &lunch).await["payee_id"].clone();
    let old = rule(cafe.as_str().unwrap(), &dining);
    let stored = id(&app.api_made("/rules", &token, old.clone()).await);

    let action = json!({"type": "delete_rule", "rule_id": stored});
    let (made, decision) = carried(&app, &token, action).await;
    assert_eq!(made["preview"]["summary"], "Delete a rule");
    let gone = change(&made, &stored, "Rule");
    assert_eq!(gone["label"], "When Payee is Lantern Cafe", "{gone}");
    assert_eq!(
        (&gone["before"], &gone["after"]),
        (&json!("Set category Dining"), &json!(null)),
        "{gone}"
    );
    assert_eq!(app.api_get("/rules", &token).await, json!([]), "rule gone");

    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "create_rule", "rule": old}),
        "undo of delete_rule"
    );
    take_back(&app, &token, undo).await;
    // It comes back under a new id, saying what it said.
    let rules = app.api_get("/rules", &token).await;
    assert_eq!(rules.as_array().unwrap().len(), 1, "{rules}");
    assert_ne!(rules[0]["id"], stored.as_str(), "a new id");
    assert_eq!(rules[0]["conditions"], old["conditions"]);
    assert_eq!(rules[0]["actions"], old["actions"]);
    assert_eq!(rules[0]["summary"], "Payee is Lantern Cafe");
}

/// A rule an Actual client wrote with a condition this API cannot say: no proposal rewrites
/// it, and its deletion keeps no undo, since no request could make it whole again.
#[tokio::test]
async fn proposals_a_rule_only_an_actual_client_can_edit_is_never_rewritten_and_leaves_no_undo() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let token = app.sign_in(support::ada()).await;
    let (_zip, budget_group) = app.uploaded(&token, HOME).await;
    let matches = json!([{"op": "matches", "field": "notes", "value": "^c", "type": "string"}]);
    let notes = json!([{"op": "set", "field": "notes", "value": "cafe", "type": "string"}]);
    let messages = rule_messages(1, "rule-actual", &matches, &notes);
    app.synced(&token, &sync_request(HOME, &budget_group, messages))
        .await;
    let stored = app.api_get("/rules", &token).await;
    assert_eq!(stored[0]["editable"], false, "{stored}");

    let checking = account(&app, &token, "Checking").await;
    let outings = group(&app, &token, "Outings").await;
    let dining = category(&app, &token, &outings, "Dining").await;
    let lunch = entered(&app, &token, &checking, "Lantern Cafe", -900).await;
    let cafe = row(&app, &token, &lunch).await["payee_id"].clone();
    let rewrite = rule(cafe.as_str().unwrap(), &dining);
    let update = json!({"type": "update_rule", "rule_id": "rule-actual", "rule": rewrite});
    let data = json!({"action": update, "note": ""});
    let code = app
        .api_refused(
            Method::POST,
            PROPOSALS,
            &token,
            Some(data),
            StatusCode::CONFLICT,
        )
        .await;
    assert_eq!(
        code, "conflict",
        "a rewrite of a rule only a client can edit"
    );

    let action = json!({"type": "delete_rule", "rule_id": "rule-actual"});
    let (_, decision) = carried(&app, &token, action).await;
    assert_eq!(decision["proposal"]["undo"], Value::Null, "{decision}");
    assert_eq!(app.api_get("/rules", &token).await, json!([]), "rule gone");
}

#[tokio::test]
async fn proposals_create_category_adds_it_to_the_group_and_the_undo_deletes_it() {
    let (app, token) = started().await;
    let trips = group(&app, &token, "Trips").await;
    let before = snapshot(&app, &token).await;

    let action = json!({"type": "create_category", "group_id": trips, "name": "Flights"});
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    assert_eq!(preview["summary"], "Add a category to Trips");
    assert_eq!(preview["affected"], 1, "{preview}");
    let new = change(&made, "", "New category");
    assert_eq!(
        (&new["label"], &new["before"], &new["after"]),
        (&json!("Flights"), &json!(null), &json!("In Trips")),
        "{new}"
    );

    let made_ids = order(&app, &token, &trips).await;
    assert_eq!(made_ids.len(), 1, "one category in Trips");
    let groups = app.api_get("/category-groups", &token).await;
    let flights = find(
        &find(&groups, "id", &trips)["categories"],
        "id",
        &made_ids[0],
    );
    assert_eq!(flights["name"], "Flights");
    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "delete_category", "category_id": made_ids[0]}),
        "undo of create_category"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(
        snapshot(&app, &token).await,
        before,
        "category deleted again"
    );
}

#[tokio::test]
async fn proposals_rename_category_renames_it_and_the_undo_gives_the_old_name_back() {
    let (app, token) = started().await;
    let trips = group(&app, &token, "Trips").await;
    let flights = category(&app, &token, &trips, "Flights").await;
    let before = snapshot(&app, &token).await;

    let action = json!({"type": "rename_category", "category_id": flights, "name": "Air"});
    let (made, decision) = carried(&app, &token, action).await;
    assert_eq!(made["preview"]["summary"], "Rename a category");
    let renamed = change(&made, &flights, "Name");
    assert_eq!(
        (&renamed["label"], &renamed["before"], &renamed["after"]),
        (&json!("Flights"), &json!("Flights"), &json!("Air")),
        "{renamed}"
    );
    let groups = app.api_get("/category-groups", &token).await;
    let now = find(&find(&groups, "id", &trips)["categories"], "id", &flights);
    assert_eq!(now["name"], "Air", "renamed");

    let undo = &decision["proposal"]["undo"];
    let expected = json!({"type": "rename_category", "category_id": flights, "name": "Flights"});
    assert_eq!(undo, &expected, "undo of rename_category");
    take_back(&app, &token, undo).await;
    assert_eq!(snapshot(&app, &token).await, before, "old name back");
}

#[tokio::test]
async fn proposals_move_category_moves_it_between_groups_and_the_undo_moves_it_back() {
    let (app, token) = started().await;
    let trips = group(&app, &token, "Trips").await;
    let home = group(&app, &token, "Home").await;
    let flights = category(&app, &token, &trips, "Flights").await;
    let trains = category(&app, &token, &trips, "Trains").await;
    let rent = category(&app, &token, &home, "Rent").await;
    let before = snapshot(&app, &token).await;

    let action = json!({
        "type": "move_category", "category_id": flights, "group_id": home, "before_id": rent,
    });
    let (made, decision) = carried(&app, &token, action).await;
    assert_eq!(made["preview"]["summary"], "Move a category to Home");
    let placed = change(&made, &flights, "Place");
    assert_eq!(placed["label"], "Flights", "{placed}");
    assert_eq!(
        (&placed["before"], &placed["after"]),
        (&json!("Trips, last"), &json!("Home, before Rent")),
        "{placed}"
    );
    assert_eq!(
        order(&app, &token, &home).await,
        [flights.clone(), rent.clone()],
        "Home after the move"
    );
    assert_eq!(
        order(&app, &token, &trips).await,
        std::slice::from_ref(&trains)
    );

    let undo = &decision["proposal"]["undo"];
    let expected = json!({
        "type": "move_category", "category_id": flights, "group_id": trips, "before_id": null,
    });
    assert_eq!(undo, &expected, "undo of move_category");
    take_back(&app, &token, undo).await;
    assert_eq!(
        snapshot(&app, &token).await,
        before,
        "category back in place"
    );
}

#[tokio::test]
async fn proposals_move_category_without_before_id_goes_last_and_comes_back_last() {
    let (app, token) = started().await;
    let trips = group(&app, &token, "Trips").await;
    let home = group(&app, &token, "Home").await;
    let flights = category(&app, &token, &trips, "Flights").await;
    let trains = category(&app, &token, &trips, "Trains").await;
    let rent = category(&app, &token, &home, "Rent").await;

    // `before_id` left out: last in the group.
    let action = json!({"type": "move_category", "category_id": trains, "group_id": home});
    let (made, decision) = carried(&app, &token, action).await;
    let placed = change(&made, &trains, "Place");
    assert_eq!(
        (&placed["before"], &placed["after"]),
        (&json!("Trips, before Flights"), &json!("Home, last")),
        "{placed}"
    );
    assert_eq!(order(&app, &token, &home).await, [rent, trains.clone()]);

    let undo = &decision["proposal"]["undo"];
    let expected = json!({
        "type": "move_category", "category_id": trains, "group_id": trips, "before_id": flights,
    });
    assert_eq!(undo, &expected, "undo of a move from the last place");
    take_back(&app, &token, undo).await;
    assert_eq!(order(&app, &token, &trips).await, [trains, flights]);
}

#[tokio::test]
async fn proposals_set_budgeted_changes_the_month_and_the_undo_sets_the_amount_it_had() {
    let (app, token) = started().await;
    let pots = group(&app, &token, "Savings Pots").await;
    let rainy = category(&app, &token, &pots, "Rainy Day").await;
    let month = this_month();
    let cell = format!("/months/{month}/categories/{rainy}");
    let first = Some(json!({"budgeted": 2000}));
    app.api_ok(Method::PATCH, &cell, &token, first).await;
    let before = snapshot(&app, &token).await;

    let action = json!({
        "type": "set_budgeted", "month": month, "category_id": rainy, "budgeted": 95000,
    });
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    let summary = preview["summary"].as_str().unwrap_or_default();
    let year = &month[..4];
    assert!(
        summary.starts_with("Change what Rainy Day is budgeted in ") && summary.ends_with(year),
        "{summary}"
    );
    assert!(!summary.contains(month.as_str()), "{summary}");
    assert_eq!(preview["affected"], 1, "{preview}");
    let cell_row = change(&made, &rainy, "Budgeted");
    assert_eq!(
        (&cell_row["label"], &cell_row["date"]),
        (&json!("Rainy Day"), &json!(month)),
        "{cell_row}"
    );
    assert_eq!(
        (&cell_row["before_amount"], &cell_row["after_amount"]),
        (&json!(2000), &json!(95000)),
        "{cell_row}"
    );
    assert!(cell_row["before"].is_null() && cell_row["after"].is_null());
    assert_eq!(budgeted(&app, &token, &pots, &rainy).await, 95000);

    let undo = &decision["proposal"]["undo"];
    let expected = json!({
        "type": "set_budgeted", "month": month, "category_id": rainy, "budgeted": 2000,
    });
    assert_eq!(undo, &expected, "undo of set_budgeted");
    take_back(&app, &token, undo).await;
    assert_eq!(budgeted(&app, &token, &pots, &rainy).await, 2000);
    assert_eq!(snapshot(&app, &token).await, before, "month as it was");
}
