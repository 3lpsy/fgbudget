//! Who may use each MCP tool, through the real router: the budget's admin, a member it was
//! shared with, a read-only key, a stranger's key, and a server with a feature switched off.
//! Every person, budget and amount is invented.

use crate::support::api::{HOME, household};
use crate::support::bridge::{capture, worker};
use crate::support::mail::{MailDesk, mail_on};
use crate::support::proposals::{
    Budget, account, budget, counts, entry, row, rule, snapshot, this_month,
};
use crate::support::{TestApp, mcp, proposals, recurring, three_users};
use axum::http::StatusCode;
use fgbudget_config::Mcp;
use fgbudget_tools::{Class, catalog};
use serde_json::{Value, json};

/// Cy's own budget.
const OTHER: &str = "9a1b2c3d-4e5f-4a6b-8c7d-0e1f2a3b4c7b";

/// One server with every feature on. Ada, an admin, owns HOME and shared it with bo; cy owns
/// OTHER. The API side reads as bo, to whom HOME is the only budget.
struct People {
    app: TestApp,
    _mail: MailDesk,
    ada: String,
    bo: String,
    admin_key: String,
    reader_key: String,
    member_key: String,
    stranger_key: String,
    made: Budget,
}

async fn people() -> People {
    let mut app = TestApp::new().await;
    app.set_mcp(mcp::on());
    app.set_proposals(proposals::on());
    app.set_recurring(recurring::on());
    let mail = mail_on(&mut app).await;
    let (ada, bo, cy) = three_users(&app).await;
    app.uploaded(&ada, HOME).await;
    app.uploaded(&cy, OTHER).await;
    let share = json!({"fileId": HOME, "userId": app.user_id(&bo).await});
    let shared = app.post("/admin/access", Some(&ada), share).await;
    assert_eq!(shared.status, StatusCode::OK, "{}", shared.body);
    let made = budget(&app, &bo).await;
    People {
        admin_key: app.key(&ada, false).await,
        reader_key: app.key(&ada, true).await,
        member_key: app.key(&bo, false).await,
        stranger_key: app.key(&cy, false).await,
        app,
        _mail: mail,
        ada,
        bo,
        made,
    }
}

/// The common collection reads all three credentials may access in the fixture.
fn reads() -> Vec<(&'static str, Value)> {
    let tools = [
        "list_accounts",
        "list_categories",
        "get_month",
        "search_transactions",
        "list_payees",
        "list_rules",
        "get_spending_report",
        "get_bank_sync_status",
        "list_recurring",
        "list_upcoming",
        "list_inbox",
        "get_mail_summary",
        "list_mail",
        "list_proposals",
    ]
    .into_iter();
    let with_arguments = tools.map(|name| {
        let mut arguments = json!({ "budget": HOME });
        if name == "get_month" {
            arguments["month"] = json!(this_month());
        }
        if name == "get_spending_report" {
            arguments["from"] = json!(this_month());
            arguments["to"] = json!(this_month());
        }
        (name, arguments)
    });
    with_arguments.collect()
}

fn names(tools: &[&'static str]) -> Vec<String> {
    tools.iter().map(|name| (*name).to_owned()).collect()
}

fn ids(listed: &Value) -> Vec<&str> {
    let budgets = listed["budgets"].as_array().unwrap().iter();
    budgets
        .map(|budget| budget["id"].as_str().unwrap())
        .collect()
}

/// A category the admin's key proposes, with the note a model would add.
fn garden(made: &Budget) -> Value {
    json!({"budget": HOME, "group_id": made.food, "name": "Invented Garden",
        "note": "Invented reason"})
}

#[tokio::test]
async fn mcp_access_every_read_answers_an_admin_a_member_and_a_read_only_key() {
    let house = people().await;
    let reads = reads();
    for key in [&house.admin_key, &house.reader_key, &house.member_key] {
        for (tool, arguments) in &reads {
            let result = house.app.mcp_done(key, tool, arguments.clone()).await;
            let schema = fgbudget_tools::find(tool).unwrap().output_schema();
            let required = schema["oneOf"][0]["required"].as_array().unwrap();
            for field in required {
                assert!(
                    result.get(field.as_str().unwrap()).is_some(),
                    "{tool} promises {field}"
                );
            }
        }
    }
    let listed = house
        .app
        .mcp_done(&house.member_key, "list_budgets", json!({}))
        .await;
    assert_eq!(ids(&listed), [HOME], "a member's budgets");
}

#[tokio::test]
async fn mcp_access_a_strangers_key_reads_and_proposes_nothing_of_the_budget() {
    let house = people().await;
    let stranger = &house.stranger_key;
    for (tool, arguments) in reads() {
        let code = house.app.mcp_refused(stranger, tool, arguments).await;
        assert_eq!(code, "exists", "a stranger's {tool}");
    }
    let code = house
        .app
        .mcp_refused(stranger, "propose_create_category", garden(&house.made));
    assert_eq!(code.await, "exists", "a stranger's proposal");
    let listed = house
        .app
        .mcp_done(stranger, "list_budgets", json!({}))
        .await;
    assert_eq!(ids(&listed), [OTHER], "a stranger's budgets");
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(
        counts(&house.app, &house.bo).await,
        none,
        "nothing proposed"
    );
}

#[tokio::test]
async fn mcp_access_a_key_that_writes_files_pending_proposals_and_changes_nothing() {
    let house = people().await;
    let (app, made, bo) = (&house.app, &house.made, house.bo.as_str());
    let savings = account(app, bo, "Invented Savings").await;
    let payee = row(app, bo, &made.rows[0]).await["payee_id"].clone();
    let before = snapshot(app, bo).await;
    let filed = [
        (
            "propose_set_category",
            json!({"transaction_ids": [made.rows[0]], "category_id": made.groceries}),
        ),
        (
            "propose_create_category",
            json!({"group_id": made.food, "name": "Invented Garden"}),
        ),
        (
            "propose_rename_category",
            json!({"category_id": made.pets, "name": "Invented Pet care"}),
        ),
        (
            "propose_set_budgeted",
            json!({"month": this_month(), "category_id": made.groceries, "budgeted": 5000}),
        ),
        (
            "propose_create_rule",
            json!({ "rule": rule(payee.as_str().unwrap(), &made.groceries) }),
        ),
        (
            "propose_create_transaction",
            json!({ "transaction": entry(&savings, "Invented Bakery", -1250) }),
        ),
    ];
    for (tool, mut arguments) in filed {
        arguments["budget"] = json!(HOME);
        let stored = app.mcp_done(&house.admin_key, tool, arguments).await;
        let shown = (stored["state"].as_str(), stored["origin"].as_str());
        assert_eq!(shown, (Some("pending"), Some("mcp")), "{tool}: {stored}");
        assert!(
            stored["origin_ref"].is_string(),
            "{tool} names its key: {stored}"
        );
    }
    let member = json!({"budget": HOME, "transaction_ids": [made.rows[1]],
        "category_id": made.pets});
    let stored = app
        .mcp_done(&house.member_key, "propose_set_category", member)
        .await;
    assert_eq!(stored["state"], "pending", "a member's: {stored}");

    assert_eq!(
        snapshot(app, bo).await,
        before,
        "a proposal changed the budget"
    );
    let seven = json!({"enabled": true, "pending": 7});
    assert_eq!(counts(app, bo).await, seven, "seven wait for a person");
    let listed = json!({"budget": HOME, "state": "pending", "size": 10});
    let page = app
        .mcp_done(&house.reader_key, "list_proposals", listed)
        .await;
    assert_eq!(page["items"].as_array().unwrap().len(), 7, "{page}");
}

#[tokio::test]
async fn mcp_access_a_read_only_key_and_a_server_without_mcp_proposals_propose_nothing() {
    let mut house = people().await;
    let reads: Vec<&str> = catalog()
        .filter(|tool| tool.class == Class::Read)
        .map(|tool| tool.name)
        .collect();
    let every: Vec<&str> = catalog()
        .filter(|tool| tool.class != Class::Write)
        .map(|tool| tool.name)
        .collect();
    let enabled = house.app.mcp_tools(&house.admin_key).await;
    assert!(enabled.iter().all(|name| every.contains(&name.as_str())));
    assert!(enabled.iter().any(|name| name == "propose_create_rule"));
    assert!(
        every
            .iter()
            .all(|name| !name.contains("approve") && !name.contains("reject"))
    );
    let before = snapshot(&house.app, &house.bo).await;

    let available_reads: Vec<_> = enabled
        .iter()
        .filter(|name| reads.contains(&name.as_str()))
        .cloned()
        .collect();
    assert_eq!(
        house.app.mcp_tools(&house.reader_key).await,
        available_reads
    );
    let refused = house.app.mcp_refused(
        &house.reader_key,
        "propose_create_category",
        garden(&house.made),
    );
    assert_eq!(refused.await, "unauthorized", "a read-only key");
    house.app.set_mcp(Mcp {
        allow_proposals: false,
        ..mcp::on()
    });
    assert_eq!(house.app.mcp_tools(&house.admin_key).await, available_reads);
    let refused = house.app.mcp_refused(
        &house.admin_key,
        "propose_create_category",
        garden(&house.made),
    );
    assert_eq!(refused.await, "unauthorized", "MCP may not propose");

    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(
        counts(&house.app, &house.bo).await,
        none,
        "nothing proposed"
    );
    assert_eq!(
        snapshot(&house.app, &house.bo).await,
        before,
        "a refusal wrote"
    );
}

#[tokio::test]
async fn mcp_access_a_feature_switched_off_hides_its_tools_and_refuses_them() {
    let mut app = TestApp::new().await;
    app.set_mcp(mcp::on());
    let token = household(&app).await;
    let key = app.key(&token, false).await;
    let always = [
        "list_budgets",
        "list_accounts",
        "list_categories",
        "get_month",
        "search_transactions",
        "list_payees",
        "list_rules",
        "get_spending_report",
        "get_bank_sync_status",
    ];
    let offered = app.mcp_tools(&key).await;
    assert!(names(&always).iter().all(|name| offered.contains(name)));
    let switched = [
        "list_recurring",
        "list_upcoming",
        "list_inbox",
        "get_mail_summary",
        "list_mail",
        "list_proposals",
    ];
    for tool in switched {
        let code = app.mcp_refused(&key, tool, json!({ "budget": HOME })).await;
        assert_eq!(code, "feature-disabled", "{tool} while off");
    }
    let proposal = json!({"budget": HOME, "group_id": "group-1", "name": "Invented"});
    let code = app
        .mcp_refused(&key, "propose_create_category", proposal)
        .await;
    assert_eq!(code, "feature-disabled", "a proposal while off");

    app.set_bridge(worker(&app, false, None));
    let tools = app.mcp_tools(&key).await;
    let has = |name: &str| tools.iter().any(|tool| tool == name);
    assert!(
        has("list_inbox") && !has("list_mail"),
        "the inbox without mail: {tools:?}"
    );
}

#[tokio::test]
async fn mcp_access_every_call_on_a_budget_is_logged_and_kept_without_its_arguments() {
    let house = people().await;
    let app = &house.app;
    let (captured, guard) = capture();
    app.mcp_done(
        &house.member_key,
        "list_accounts",
        json!({ "budget": HOME }),
    )
    .await;
    let refused = app.mcp_refused(
        &house.reader_key,
        "propose_create_category",
        garden(&house.made),
    );
    assert_eq!(refused.await, "unauthorized");
    let filed = app.mcp_done(
        &house.admin_key,
        "propose_create_category",
        garden(&house.made),
    );
    let filed = filed.await;
    drop(guard);

    let lines = captured.lines();
    let called: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("tool called"))
        .collect();
    assert_eq!(called.len(), 3, "one line a call: {called:?}");
    assert!(
        called.iter().all(|line| !line.contains("Invented")),
        "{called:?}"
    );
    let path = format!("/activity/page?budget={HOME}&action=tool.called");
    let log = app.api_get(&path, &house.ada).await;
    assert!(
        !log.to_string().contains("Invented"),
        "no argument is kept: {log}"
    );
    let items = log["items"].as_array().unwrap();
    assert_eq!(items.len(), 3, "{log}");
    assert!(items.iter().all(|item| item["actor"] == "mcp"), "{log}");
    let kept = |tool: &str, outcome: &str| {
        let found = items
            .iter()
            .find(|item| item["subject"] == tool && item["detail"]["outcome"] == outcome);
        found.unwrap_or_else(|| panic!("no {outcome} {tool} in {log}"))["detail"].clone()
    };
    assert_eq!(kept("list_accounts", "done")["class"], "read");
    let refusal = kept("propose_create_category", "refused");
    assert_eq!(refusal["reason"], "unauthorized");
    assert!(refusal["proposal_id"].is_null(), "{refusal}");
    let proposal = kept("propose_create_category", "done");
    assert_eq!(proposal["proposal_id"], filed["id"], "{proposal}");
    assert_eq!(proposal["origin_ref"], filed["origin_ref"], "{proposal}");
}
