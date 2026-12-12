//! Merging, linking as a transfer and splitting apart through the real router: the routes,
//! the `merged` mark on a transaction, and who may call them. Every payee and amount is invented.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, household, keys};
use crate::support::budget::{NODE_A, envelope, sync_request};
use axum::http::{Method, StatusCode};
use chrono::Utc;
use serde_json::{Value, json};

fn id(value: &Value) -> String {
    value["id"].as_str().unwrap().to_owned()
}

async fn entered(app: &TestApp, token: &str, account: &str, payee: &str, amount: i64) -> String {
    let data = json!({
        "date": Utc::now().date_naive().format("%Y-%m-%d").to_string(), "account_id": account,
        "payee_name": payee, "category_id": null, "amount": amount, "notes": "",
        "cleared": false, "transfer_account_id": null, "splits": [],
    });
    id(&app.api_made("/transactions", token, data).await)
}

async fn listed(app: &TestApp, token: &str) -> Vec<Value> {
    let page = app.api_get("/transactions?size=100", token).await;
    page["items"].as_array().unwrap().clone()
}

#[tokio::test]
async fn merge_candidates_merge_and_split_apart_through_the_api() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    let checking = id(&app.api_made("/accounts", &token, data).await);
    let kept = entered(&app, &token, &checking, "Lantern Cafe", -1250).await;
    let other = entered(&app, &token, &checking, "", -1250).await;
    entered(&app, &token, &checking, "Harbor Vet", -9900).await;

    let path = format!("/transactions/{other}/merge-candidates");
    let found = app.api_get(&path, &token).await;
    assert_eq!(keys(&found), ["items"]);
    let items = found["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{found}");
    let shape = [
        "amount_off",
        "counterpart",
        "days_apart",
        "link",
        "score",
        "source",
        "transaction",
    ];
    assert_eq!(keys(&items[0]), shape);
    assert_eq!(items[0]["transaction"]["id"], kept.as_str());
    assert_eq!(items[0]["source"], "manual");
    assert_eq!(items[0]["link"], "merge");
    assert_eq!(
        (&items[0]["amount_off"], &items[0]["days_apart"]),
        (&json!(0), &json!(0))
    );

    // A read-only key reads the candidates and may not merge.
    let reader = app.key(&token, true).await;
    app.api_get(&path, &reader).await;
    let merge = format!("/transactions/{kept}/merge");
    let body = json!({"other_id": other});
    let forbidden = StatusCode::FORBIDDEN;
    let post = Method::POST;
    app.api_refused(post.clone(), &merge, &reader, Some(body.clone()), forbidden)
        .await;

    let merged = app
        .api_ok(post.clone(), &merge, &token, Some(body.clone()))
        .await;
    assert_eq!(merged["id"], kept.as_str());
    assert_eq!(
        merged["merged"],
        json!({"count": 1, "can_split": true, "kind": "merge"})
    );
    assert_eq!(merged["payee_name"], "Lantern Cafe");
    let rows = listed(&app, &token).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let row = rows.iter().find(|row| row["id"] == kept.as_str()).unwrap();
    assert_eq!(row["merged"]["count"], 1);
    assert!(rows.iter().all(|row| row["id"] != other.as_str()));
    // The absorbed one is gone, and a transaction is not merged with itself.
    let missing = StatusCode::NOT_FOUND;
    app.api_refused(post.clone(), &merge, &token, Some(body), missing)
        .await;
    let own = json!({"other_id": kept});
    let bad = StatusCode::BAD_REQUEST;
    app.api_refused(post.clone(), &merge, &token, Some(own), bad)
        .await;

    let apart = format!("/transactions/{kept}/split-apart");
    app.api_refused(post.clone(), &apart, &reader, None, forbidden)
        .await;
    let ignore = format!("/transactions/{kept}/ignore");
    app.api_ok(post.clone(), &ignore, &token, None).await;
    app.api_refused(post.clone(), &apart, &token, None, StatusCode::CONFLICT)
        .await;
    let restore = format!("/transactions/{kept}/restore");
    app.api_ok(post.clone(), &restore, &token, None).await;
    let split = app.api_ok(post.clone(), &apart, &token, None).await;
    assert_eq!(keys(&split), ["kept", "restored"]);
    assert_eq!(split["restored"]["id"], other.as_str());
    assert_eq!(split["restored"]["payee_name"], "");
    assert_eq!(split["kept"]["id"], kept.as_str());
    assert!(split["kept"].get("merged").is_none());
    let rows = listed(&app, &token).await;
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows.iter().all(|row| row.get("merged").is_none()));

    // Split apart once: nothing left to split, and the pair is not offered again.
    app.api_refused(post, &apart, &token, None, missing).await;
    let found = app.api_get(&path, &token).await;
    assert_eq!(found["items"], json!([]));
}

/// A timestamp of this moment, `ahead` milliseconds on, from another node: an Actual client's.
fn client_stamp(ahead: i64) -> String {
    let at = Utc::now() + chrono::Duration::milliseconds(ahead);
    format!("{}-0000-{NODE_A}", at.format("%Y-%m-%dT%H:%M:%S%.3fZ"))
}

async fn checking(app: &TestApp, token: &str) -> String {
    let data = json!({
        "name": "Checking", "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

#[tokio::test]
async fn merge_source_is_phone_for_a_row_another_sync_node_first_wrote() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let account = checking(&app, &token).await;
    let typed = entered(&app, &token, &account, "Lantern Cafe", -1250).await;

    // An Actual client enters the same purchase: its node writes the row's first messages.
    let phone = "7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c77";
    let day = Utc::now().date_naive().format("%Y%m%d").to_string();
    let columns = [
        ("acct", format!("S:{account}")),
        ("amount", "N:-1250".to_owned()),
        ("date", format!("N:{day}")),
    ];
    let messages = columns.iter().enumerate().map(|(index, (column, value))| {
        envelope(
            &client_stamp(index as i64),
            "transactions",
            phone,
            column,
            value,
        )
    });
    app.synced(&token, &sync_request(HOME, &group, messages.collect()))
        .await;
    // The server edits it afterwards; who made it does not change.
    let path = format!("/transactions/{phone}");
    let edit = json!({
        "date": Utc::now().date_naive().format("%Y-%m-%d").to_string(), "account_id": account, "payee_name": "", "category_id": null,
        "amount": -1250, "notes": "lunch", "cleared": false, "transfer_account_id": null,
        "splits": [],
    });
    app.api_ok(Method::PUT, &path, &token, Some(edit)).await;

    let offered = |found: &Value| -> Vec<(String, String)> {
        let items = found["items"].as_array().unwrap().iter();
        items
            .map(|item| {
                (
                    id(&item["transaction"]),
                    item["source"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let found = app
        .api_get(&format!("/transactions/{typed}/merge-candidates"), &token)
        .await;
    assert_eq!(offered(&found), [(phone.to_owned(), "phone".to_owned())]);
    let found = app
        .api_get(&format!("/transactions/{phone}/merge-candidates"), &token)
        .await;
    assert_eq!(offered(&found), [(typed, "manual".to_owned())]);
}

#[tokio::test]
async fn merge_absorbed_row_a_real_sync_revives_is_gone_again_after_that_sync() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let account = checking(&app, &token).await;
    let kept = entered(&app, &token, &account, "Lantern Cafe", -1250).await;
    let other = entered(&app, &token, &account, "", -1250).await;
    let merge = format!("/transactions/{kept}/merge");
    app.api_ok(
        Method::POST,
        &merge,
        &token,
        Some(json!({"other_id": other})),
    )
    .await;

    // A client that never saw the merge edits the absorbed row and brings it back to life,
    // stamped after the merge so its writes win over the server's.
    let writes = [("notes", "S:still here"), ("tombstone", "N:0")];
    let messages = writes.iter().enumerate().map(|(index, (column, value))| {
        envelope(
            &client_stamp(2_000 + index as i64),
            "transactions",
            &other,
            column,
            value,
        )
    });
    let answer = app
        .synced(&token, &sync_request(HOME, &group, messages.collect()))
        .await;
    assert!(!answer.messages.is_empty());

    // The revival is undone by the time the sync has answered: the row is deleted again.
    let rows = listed(&app, &token).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["id"], kept.as_str());
    assert_eq!(
        rows[0]["merged"],
        json!({"count": 1, "can_split": true, "kind": "merge"})
    );
    assert_eq!(rows[0]["notes"], "");
    // The next sync tells the client so: the newest word on the row's tombstone is deleted.
    let later = app
        .synced(&token, &sync_request(HOME, &group, Vec::new()))
        .await;
    let buried = later
        .messages
        .iter()
        .map(|message| {
            (
                message.timestamp.clone(),
                fgbudget_sync_proto::decode::<fgbudget_sync_proto::Message>(&message.content)
                    .unwrap(),
            )
        })
        .filter(|(_, message)| message.row == other && message.column == "tombstone")
        .max_by(|one, two| one.0.cmp(&two.0));
    assert_eq!(buried.unwrap().1.value, "N:1");

    // Splitting apart is still the way to get it back, as it was before the merge.
    let apart = format!("/transactions/{kept}/split-apart");
    let split = app.api_ok(Method::POST, &apart, &token, None).await;
    assert_eq!(split["restored"]["id"], other.as_str());
    assert_eq!(listed(&app, &token).await.len(), 2);
}

async fn account(app: &TestApp, token: &str, name: &str) -> String {
    let data = json!({
        "name": name, "kind": "checking", "on_budget": true, "starting_balance": 0,
    });
    id(&app.api_made("/accounts", token, data).await)
}

/// The newest value a sync client is told for one column of one transaction.
fn told(answer: &fgbudget_sync_proto::SyncResponse, row: &str, column: &str) -> Option<String> {
    let messages = answer.messages.iter().map(|message| {
        let content = &message.content;
        let decoded = fgbudget_sync_proto::decode::<fgbudget_sync_proto::Message>(content);
        (message.timestamp.clone(), decoded.unwrap())
    });
    messages
        .filter(|(_, message)| message.row == row && message.column == column)
        .max_by(|one, two| one.0.cmp(&two.0))
        .map(|(_, message)| message.value)
}

#[tokio::test]
async fn link_transfer_route_links_two_rows_and_split_apart_undoes_it_for_a_sync_client() {
    let app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_zip, group) = app.uploaded(&token, HOME).await;
    let checking = account(&app, &token, "Checking").await;
    let card = account(&app, &token, "Card").await;
    let out = entered(&app, &token, &checking, "Card Autopay", -42_000).await;
    let back = entered(&app, &token, &card, "Payment Thank You", 42_000).await;
    let refund = entered(&app, &token, &checking, "Lantern Cafe", 42_000).await;

    // The twin in the other account is offered as a transfer, and alone it scores high.
    let path = format!("/transactions/{out}/merge-candidates");
    let found = app.api_get(&path, &token).await;
    let items = found["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{found}");
    assert_eq!(items[0]["transaction"]["id"], back.as_str());
    assert_eq!(
        (
            &items[0]["link"],
            &items[0]["counterpart"],
            &items[0]["score"]
        ),
        (&json!("transfer"), &json!(false), &json!(100))
    );

    let link = format!("/transactions/{out}/link-transfer");
    let body = json!({"other_id": back});
    let post = Method::POST;
    let (bad, missing) = (StatusCode::BAD_REQUEST, StatusCode::NOT_FOUND);
    let reader = app.key(&token, true).await;
    let forbidden = StatusCode::FORBIDDEN;
    app.api_refused(post.clone(), &link, &reader, Some(body.clone()), forbidden)
        .await;
    // Itself, a row of the same account, and a row that is not there.
    for (other, status) in [(&out, bad), (&refund, bad), (&group, missing)] {
        let refused = json!({"other_id": other});
        app.api_refused(post.clone(), &link, &token, Some(refused), status)
            .await;
    }
    // A reconciled half is locked: 409 until a client unlocks it.
    for (ahead, value, status) in [(0, "N:1", Some(StatusCode::CONFLICT)), (50, "N:0", None)] {
        let lock = envelope(
            &client_stamp(ahead),
            "transactions",
            &back,
            "reconciled",
            value,
        );
        app.synced(&token, &sync_request(HOME, &group, vec![lock]))
            .await;
        if let Some(status) = status {
            app.api_refused(post.clone(), &link, &token, Some(body.clone()), status)
                .await;
        }
    }

    let linked = app
        .api_ok(post.clone(), &link, &token, Some(body.clone()))
        .await;
    assert_eq!(linked["id"], out.as_str());
    let mark = json!({"count": 1, "can_split": true, "kind": "transfer"});
    assert_eq!(linked["merged"], mark);
    assert_eq!(
        (
            &linked["transfer_account_id"],
            &linked["transfer_account_name"]
        ),
        (&json!(card), &json!("Card"))
    );
    assert_eq!(
        (&linked["amount"], &linked["payee_id"]),
        (&json!(-42_000), &json!(null))
    );
    let rows = listed(&app, &token).await;
    assert_eq!(rows.len(), 3, "{rows:?}");
    let other = rows.iter().find(|row| row["id"] == back.as_str()).unwrap();
    assert_eq!(other["merged"], mark);
    assert_eq!(other["transfer_account_id"], checking.as_str());
    assert_eq!(other["amount"], 42_000);
    // Linked once: neither half is linked again.
    app.api_refused(post.clone(), &link, &token, Some(body), bad)
        .await;

    // A real sync client is told a whole transfer: each row names the other.
    let answer = app
        .synced(&token, &sync_request(HOME, &group, Vec::new()))
        .await;
    assert_eq!(
        told(&answer, &out, "transferred_id"),
        Some(format!("S:{back}"))
    );
    assert_eq!(
        told(&answer, &back, "transferred_id"),
        Some(format!("S:{out}"))
    );

    // Split apart by the other half: both are plain rows again, with their payees.
    let apart = format!("/transactions/{back}/split-apart");
    app.api_refused(post.clone(), &apart, &reader, None, forbidden)
        .await;
    let split = app.api_ok(post.clone(), &apart, &token, None).await;
    assert_eq!(
        (&split["kept"]["id"], &split["restored"]["id"]),
        (&json!(out), &json!(back))
    );
    for (row, payee) in [
        (&split["kept"], "Card Autopay"),
        (&split["restored"], "Payment Thank You"),
    ] {
        assert_eq!(row["payee_name"], payee);
        assert!(row["transfer_account_id"].is_null() && row.get("merged").is_none());
    }
    let answer = app
        .synced(&token, &sync_request(HOME, &group, Vec::new()))
        .await;
    for row in [&out, &back] {
        assert_eq!(told(&answer, row, "transferred_id").as_deref(), Some("0:"));
    }
    // The pair is remembered as not the same: not offered again, nothing left to split.
    app.api_refused(post, &apart, &token, None, missing).await;
    assert_eq!(app.api_get(&path, &token).await["items"], json!([]));
}
