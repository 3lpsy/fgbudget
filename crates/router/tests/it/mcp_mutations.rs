//! Direct transaction tools use the same budget scope and edit handlers as the web UI.

use crate::support::api::HOME;
use crate::support::proposals::{account, budget, listed, row};
use crate::support::{TestApp, mcp, three_users};
use axum::http::Method;
use fgbudget_auth::{Actor, Via};
use fgbudget_orm::proposal::Origin;
use fgbudget_tools::{Caller, Class, Outcome, call, offered};
use serde_json::{Value, json};

const TX: &str = "6d573b05-2914-48c2-9700-391910b7a9b7";

async fn caller(app: &TestApp, token: &str, via: Via) -> Caller {
    let user = fgbudget_queries::find_user(&app.db, &app.user_id(token).await)
        .await
        .unwrap()
        .unwrap();
    Caller {
        actor: Actor::new(user, via),
        origin: Origin::Mcp,
        origin_ref: None,
        may_propose: true,
    }
}

fn grant(may_write: bool) -> Via {
    Via::McpGrant {
        grant_id: "test-grant".into(),
        budget_writes: may_write,
        may_write,
        may_propose: false,
    }
}

async fn run(app: &TestApp, caller: &Caller, name: &str, args: Value) -> Outcome {
    call(&app.state, caller, name, args).await.unwrap()
}

async fn refused(app: &TestApp, caller: &Caller, name: &str, args: Value, why: &str) {
    let outcome = run(app, caller, name, args).await;
    assert!(
        matches!(&outcome, Outcome::Refused { code, .. } if code == why),
        "{name}: {outcome:?}"
    );
}

async fn done(app: &TestApp, caller: &Caller, name: &str, args: Value) -> Value {
    let outcome = run(app, caller, name, args).await;
    let Outcome::Done(fields) = outcome else {
        panic!("{name}: {outcome:?}")
    };
    Value::Object(fields)
}

#[tokio::test]
async fn writes_require_a_current_write_grant_and_an_authorized_budget() {
    let mut app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    app.uploaded(&ada, HOME).await;
    let writer = caller(&app, &ada, grant(true)).await;
    let reader = caller(&app, &ada, grant(false)).await;
    let legacy = caller(&app, &ada, Via::OAuth { read_only: false }).await;
    let stranger = caller(&app, &bo, grant(true)).await;
    let mut assistant = writer.clone();
    assistant.origin = Origin::Assistant;
    let account = account(&app, &ada, "Checking").await;
    let args = json!({"budget":HOME,"transaction_id":TX,"account_id":account,"payee_name":"","date":"2026-03-12","amount":71});
    app.set_mcp(mcp::on());
    refused(
        &app,
        &writer,
        "create_transaction",
        args.clone(),
        "feature-disabled",
    )
    .await;
    app.set_mcp(fgbudget_config::Mcp {
        allow_writes: true,
        ..mcp::on()
    });
    for who in [&reader, &legacy, &assistant] {
        assert!(
            offered(&app.state, who)
                .iter()
                .all(|tool| tool.class != Class::Write)
        );
        refused(
            &app,
            who,
            "create_transaction",
            args.clone(),
            "unauthorized",
        )
        .await;
    }
    for read_only in [true, false] {
        let key = app.key(&ada, read_only).await;
        assert!(
            !app.mcp_tools(&key)
                .await
                .iter()
                .any(|name| name == "create_transaction")
        );
        assert_eq!(
            app.mcp_refused(&key, "create_transaction", args.clone())
                .await,
            "unauthorized"
        );
    }
    refused(&app, &stranger, "create_transaction", args, "exists").await;
    assert!(listed(&app, &ada).await.iter().all(|r| r["id"] != TX));
}

#[tokio::test]
async fn direct_transactions_sync_use_single_row_guards_and_resist_replays() {
    let mut app = TestApp::new().await;
    let (ada, _, _) = three_users(&app).await;
    app.uploaded(&ada, HOME).await;
    app.set_mcp(fgbudget_config::Mcp {
        allow_writes: true,
        ..mcp::on()
    });
    let writer = caller(&app, &ada, grant(true)).await;
    let available = offered(&app.state, &writer);
    for name in [
        "create_transaction",
        "set_transaction_payee",
        "set_transaction_category",
        "set_transaction_cleared",
        "ignore_transaction",
        "confirm_credit_payment",
    ] {
        assert!(
            available
                .iter()
                .any(|tool| tool.class == Class::Write && tool.name == name)
        );
    }
    let made = budget(&app, &ada).await;
    let bank = account(&app, &ada, "Cash").await;
    let create = json!({"budget":HOME,"transaction_id":TX,"account_id":bank,"amount":-175,"date":"2026-03-14","payee_name":"Counter","notes":"Lunch"});
    let (first, second) = tokio::join!(
        run(&app, &writer, "create_transaction", create.clone()),
        run(&app, &writer, "create_transaction", create.clone())
    );
    let (ok, no) = if matches!(first, Outcome::Done(_)) {
        (first, second)
    } else {
        (second, first)
    };
    assert!(
        matches!(ok,Outcome::Done(ref answer) if answer["transaction_id"]==TX),
        "{ok:?}"
    );
    assert!(
        matches!(no,Outcome::Refused{ref code,..} if code=="conflict"),
        "{no:?}"
    );
    assert_eq!(
        listed(&app, &ada)
            .await
            .iter()
            .filter(|row| row["id"] == TX)
            .count(),
        1
    );
    for (name, field, value) in [
        (
            "set_transaction_category",
            "category_id",
            json!(made.groceries),
        ),
        ("set_transaction_payee", "payee_name", json!("Market")),
        ("set_transaction_cleared", "cleared", json!(true)),
    ] {
        let edit = json!({"budget":HOME,"transaction_id":TX,field:value});
        let result = done(&app, &writer, name, edit).await;
        assert_eq!(
            result,
            json!({"transaction_id":TX,"applied":1,"skipped":[]})
        );
        assert_eq!(row(&app, &ada, TX).await[field], value);
    }
    let deleted = app
        .api(
            Method::DELETE,
            &format!("/transactions/{TX}"),
            Some(&ada),
            None,
        )
        .await;
    assert!(deleted.status.is_success(), "{}", deleted.body);
    refused(&app, &writer, "create_transaction", create, "conflict").await;
    let skipped = done(
        &app,
        &writer,
        "set_transaction_cleared",
        json!({"budget":HOME,"transaction_id":TX,"cleared":false}),
    )
    .await;
    assert_eq!(skipped["applied"], 0);
    assert_eq!(skipped["skipped"][0]["id"], TX);
}

#[tokio::test]
async fn expanded_writes_require_new_consent_and_reference_reads_respect_file_access() {
    use crate::support::reference::{pasted, reference_on};
    let mut app = TestApp::new().await;
    let (ada, bo, _) = three_users(&app).await;
    app.uploaded(&ada, HOME).await;
    app.set_mcp(fgbudget_config::Mcp {
        allow_writes: true,
        ..mcp::on()
    });
    reference_on(
        &mut app,
        None,
        fgbudget_reference_jobs::ReferenceSettings::default(),
    );
    let saved = pasted(&app, &ada, "Invented orders", "One two three").await;
    let doc = json!({"budget":HOME,"id":saved["document"]["id"],"offset":4,"limit":3});
    let key = app.key(&ada, true).await;
    let page = app
        .mcp_done(&key, "get_reference_document", doc.clone())
        .await;
    assert_eq!(page["text"], "two");
    assert_eq!(page["next_offset"], 7);
    let stranger = app.key(&bo, true).await;
    assert_eq!(
        app.mcp_refused(&stranger, "get_reference_document", doc)
            .await,
        "exists"
    );
    let old = caller(
        &app,
        &ada,
        Via::McpGrant {
            grant_id: "earlier-grant".into(),
            may_write: true,
            budget_writes: false,
            may_propose: false,
        },
    )
    .await;
    let typed = json!({"budget":HOME,"data":{"name":"Invented corner shop"}});
    assert!(
        offered(&app.state, &old)
            .iter()
            .any(|t| t.name == "create_transaction")
    );
    assert!(
        offered(&app.state, &old)
            .iter()
            .all(|t| t.name != "create_payee")
    );
    refused(&app, &old, "create_payee", typed.clone(), "unauthorized").await;
    assert_eq!(
        app.mcp_refused(&key, "create_payee", typed.clone()).await,
        "unauthorized"
    );
    let writer = caller(&app, &ada, grant(true)).await;
    let created = done(&app, &writer, "create_payee", typed).await;
    assert!(created["id"].is_string());
    let found = app
        .mcp_done(
            &key,
            "list_payees",
            json!({"budget":HOME,"search":"Invented corner shop"}),
        )
        .await;
    assert!(
        found["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == created["id"])
    );
}
