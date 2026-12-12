//! Rules that cannot do what they say, through the real router: a category that is gone and
//! two rules with the same conditions and different categories. Every payee is invented.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, find, keys};
use crate::support::budget::{rule_messages, sync_request};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};

const GONE: &str = "Its category no longer exists, so it sets none.";
const WINS: &str = "Another rule has the same conditions and sets a different category. This one \
                    runs last, so its category is the one set.";

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn category(app: &TestApp, token: &str, name: &str) -> String {
    let group = json!({ "name": format!("{name} group") });
    let group = app.api_made("/category-groups", token, group).await;
    let data = json!({"group_id": group["id"], "name": name});
    id(&app.api_made("/categories", token, data).await)
}

async fn payee(app: &TestApp, token: &str, name: &str) -> String {
    id(&app
        .api_made("/payees", token, json!({ "name": name }))
        .await)
}

/// "Payee is" one payee, setting one category, as this API takes a rule.
fn payee_rule(payee: &str, category: &str) -> Value {
    json!({
        "match": "all",
        "conditions": [{"field": "payee", "op": "is", "value": payee}],
        "actions": [{"field": "category", "value": category}],
    })
}

/// The same rule's two columns as an Actual client stores them.
fn stored(payee: &str, category: &str) -> (Value, Value) {
    let conditions = json!([{"op": "is", "field": "description", "value": payee, "type": "id"}]);
    let actions = json!([{"op": "set", "field": "category", "value": category, "type": "id"}]);
    (conditions, actions)
}

#[tokio::test]
async fn rule_problems_a_rule_into_another_rules_conditions_with_another_category_is_refused() {
    let app = TestApp::new().await;
    let token = support::api::household(&app).await;
    let dining = category(&app, &token, "Dining").await;
    let fuel = category(&app, &token, "Fuel").await;
    let cafe = payee(&app, &token, "Lantern Cafe").await;
    let first = app.api_made("/rules", &token, payee_rule(&cafe, &dining));
    let first = first.await;
    assert!(!keys(&first).contains(&"problems"), "{first}");

    // The same conditions with another category: which would decide is not evident.
    let twin = payee_rule(&cafe, &fuel);
    let reply = app.api(Method::POST, "/rules", Some(&token), Some(twin.clone()));
    let reply = reply.await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    assert!(reply.body.contains("sets Dining"), "{}", reply.body);
    // One condition matches the same under "any".
    let mut any = twin.clone();
    any["match"] = json!("any");
    let reply = app
        .api(Method::POST, "/rules", Some(&token), Some(any))
        .await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);

    // A narrower rule is another rule; editing it into the first one's conditions is not.
    let mut narrow = twin.clone();
    let noted = json!({"field": "notes", "op": "contains", "value": "tank"});
    narrow["conditions"].as_array_mut().unwrap().push(noted);
    let second = app.api_made("/rules", &token, narrow).await;
    let path = format!("/rules/{}", id(&second));
    let reply = app.api(Method::PUT, &path, Some(&token), Some(twin)).await;
    assert_eq!(reply.status, StatusCode::CONFLICT, "{}", reply.body);
    // A rule may be saved again as it is, and moved to the other's category.
    let same = payee_rule(&cafe, &dining);
    let path = format!("/rules/{}", id(&first));
    app.api_ok(Method::PUT, &path, &token, Some(same)).await;

    // A category the budget does not have is not a rule's to set.
    let nowhere = payee_rule(&cafe, "no-such-category");
    let reply = app.api(Method::POST, "/rules", Some(&token), Some(nowhere));
    assert_eq!(reply.await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.api_get("/rules", &token)
            .await
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn rule_problems_conflicts_and_missing_categories_of_stored_rules_are_said_in_the_list() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let dining = category(&app, &token, "Dining").await;
    let fuel = category(&app, &token, "Fuel").await;
    let cafe = payee(&app, &token, "Lantern Cafe").await;
    // As an Actual client writes them: nothing here refused these.
    let (conditions, to_dining) = stored(&cafe, &dining);
    let (_, to_fuel) = stored(&cafe, &fuel);
    let (_, to_nothing) = stored(&cafe, "no-such-category");
    let noted = json!([{"op": "contains", "field": "notes", "value": "pie", "type": "string"}]);
    let mut messages = rule_messages(1, "rule-a", &conditions, &to_dining);
    messages.extend(rule_messages(10, "rule-b", &conditions, &to_fuel));
    messages.extend(rule_messages(20, "rule-gone", &noted, &to_nothing));
    app.synced(&token, &sync_request(HOME, &group, messages))
        .await;

    let rules = app.api_get("/rules", &token).await;
    let loses = "A rule with the same conditions runs later and sets Fuel, so this one's \
                 category is not kept.";
    assert_eq!(find(&rules, "id", "rule-a")["problems"], json!([loses]));
    assert_eq!(find(&rules, "id", "rule-b")["problems"], json!([WINS]));
    let gone = find(&rules, "id", "rule-gone");
    assert_eq!(gone["problems"], json!([GONE]));
    assert_eq!(gone["outcome"], "Set category a deleted category");
    // A page says the same of its rules, whichever page the other rule is on.
    let page = app.api_get("/rules/page?size=1", &token).await;
    assert_eq!(page["items"][0]["id"], "rule-a");
    assert_eq!(page["items"][0]["problems"], json!([loses]));

    // Nothing was rewritten: the three rules are as their client stored them.
    assert_eq!(find(&rules, "id", "rule-a")["actions"][0]["value"], dining);
    assert_eq!(rules.as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn rule_problems_deleting_a_category_repoints_or_removes_the_rules_that_set_it() {
    let app = TestApp::new().await;
    let token = support::api::household(&app).await;
    let dining = category(&app, &token, "Dining").await;
    let snacks = category(&app, &token, "Snacks").await;
    let treats = category(&app, &token, "Treats").await;
    let cafe = payee(&app, &token, "Lantern Cafe").await;
    let moved = app.api_made("/rules", &token, payee_rule(&cafe, &snacks));
    let moved = id(&moved.await);
    let noted = |word: &str, actions: Value| {
        json!({
            "match": "all",
            "conditions": [{"field": "notes", "op": "contains", "value": word}],
            "actions": actions,
        })
    };
    let both =
        json!([{"field": "category", "value": treats}, {"field": "cleared", "value": "true"}]);
    let trimmed = id(&app.api_made("/rules", &token, noted("tea", both)).await);
    let only = json!([{"field": "category", "value": treats}]);
    let emptied = id(&app.api_made("/rules", &token, noted("pie", only)).await);

    // Merged into another category: the rule sets that one from then on.
    let path = format!("/categories/{snacks}?move_to={dining}");
    app.api_ok(Method::DELETE, &path, &token, None).await;
    let rules = app.api_get("/rules", &token).await;
    let rule = find(&rules, "id", &moved);
    assert_eq!(
        rule["actions"],
        json!([{"field": "category", "value": dining}])
    );
    assert_eq!(rule["outcome"], "Set category Dining");
    assert!(!keys(rule).contains(&"problems"), "{rule}");

    // Deleted with nowhere to go: the rule keeps what else it does, and one that did
    // nothing else goes with the category.
    let path = format!("/categories/{treats}");
    app.api_ok(Method::DELETE, &path, &token, None).await;
    let rules = app.api_get("/rules", &token).await;
    let rule = find(&rules, "id", &trimmed);
    assert_eq!(
        rule["actions"],
        json!([{"field": "cleared", "value": "true"}])
    );
    assert!(!keys(rule).contains(&"problems"), "{rule}");
    let left: Vec<&str> = rules
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule["id"].as_str().unwrap())
        .collect();
    assert!(!left.contains(&emptied.as_str()), "{rules}");
    assert_eq!(left.len(), 2);
}
