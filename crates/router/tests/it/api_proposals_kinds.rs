//! The kinds of proposal that change transactions, through the real router: what each
//! preview says, that creating it writes nothing, what approving changes, and that its undo
//! is one ordinary request that puts the budget back. Every payee and amount is invented.

use crate::support::TestApp;
use crate::support::api::{HOME, household, keys};
use crate::support::bridge::worker;
use crate::support::proposals::{
    PROPOSALS, account, approved, carried, category, change, counts, entered, entry, group, id,
    ledger, listed, on, proposed, row, skip, snapshot, started, take_back, today,
};
use axum::http::{Method, StatusCode};
use chrono::Utc;
use fgbudget_bridge_fixtures::FakeModel;
use serde_json::{Value, json};

#[tokio::test]
async fn proposals_set_category_files_plain_rows_and_skips_a_transfer_a_split_and_a_missing_id() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let savings = account(&app, &token, "Savings").await;
    let food = group(&app, &token, "Food").await;
    let groceries = category(&app, &token, &food, "Groceries").await;
    let dining = category(&app, &token, &food, "Dining").await;
    let first = entered(&app, &token, &checking, "Pelican Grocery", -1200).await;
    let second = entered(&app, &token, &checking, "Fernhill Market", -3400).await;
    let mut moved = entry(&checking, "", -5000);
    moved["transfer_account_id"] = json!(savings);
    let transfer = id(&app.api_made("/transactions", &token, moved).await);
    let mut parts = entry(&checking, "Lantern Cafe", -1000);
    parts["splits"] = json!([
        {"category_id": groceries, "amount": -700, "notes": ""},
        {"category_id": dining, "amount": -300, "notes": ""},
    ]);
    let split = id(&app.api_made("/transactions", &token, parts).await);
    let before = snapshot(&app, &token).await;

    let named = json!([first, second, transfer, split, "no-such-row"]);
    let action = json!({
        "type": "set_category", "transaction_ids": named, "category_id": groceries,
    });
    let (made, decision) = carried(&app, &token, action.clone()).await;
    let shape = [
        "action",
        "created_at",
        "decided_at",
        "decided_by",
        "expires_at",
        "id",
        "kind",
        "note",
        "origin",
        "origin_ref",
        "preview",
        "proposed_by",
        "reason",
        "revised_at",
        "state",
        "undo",
    ];
    assert_eq!(keys(&made), shape, "proposal shape");
    assert_eq!(made["action"], action, "action as sent");
    assert_eq!(
        (&made["origin"], &made["origin_ref"], &made["proposed_by"]),
        (&json!("person"), &json!(null), &json!("Ada Example")),
        "who proposed"
    );
    assert!(made["decided_at"].is_null() && made["revised_at"].is_null());
    assert!(made["expires_at"].as_i64() > made["created_at"].as_i64());

    let preview = &made["preview"];
    assert_eq!(
        keys(preview),
        ["affected", "more", "rows", "skipped", "summary"],
        "preview shape"
    );
    assert_eq!(
        preview["summary"],
        "Set category to Groceries on 2 transactions"
    );
    assert_eq!(
        (&preview["affected"], &preview["skipped"], &preview["more"]),
        (&json!(2), &json!(3), &json!(0)),
        "counts of {preview}"
    );
    assert_eq!(preview["rows"].as_array().unwrap().len(), 5, "{preview}");
    let filed = json!({
        "id": first, "label": "Pelican Grocery", "date": today(), "account": "Checking",
        "amount": -1200, "field": "Category", "before": null, "after": "Groceries",
        "before_amount": null, "after_amount": null, "skipped": null,
    });
    assert_eq!(change(&made, &first, "Category"), &filed, "first row");
    assert_eq!(change(&made, &second, "Category")["after"], "Groceries");
    assert_eq!(skip(&made, &transfer), "transfer", "the transfer");
    assert_eq!(skip(&made, &split), "split", "the split");
    assert_eq!(skip(&made, "no-such-row"), "not_found", "the missing id");

    let applied = &decision["proposal"];
    assert_eq!(applied["decided_by"], "Ada Example", "who approved");
    assert!(applied["decided_at"].is_i64(), "decided_at of {applied}");
    for filed in [&first, &second] {
        let now = row(&app, &token, filed).await;
        assert_eq!(now["category_id"], groceries.as_str(), "filed {filed}");
    }
    for left in [&transfer, &split] {
        let now = row(&app, &token, left).await;
        assert_eq!(now["category_id"], Value::Null, "left alone {left}");
    }

    let undo = &applied["undo"];
    assert_eq!(undo["type"], "restore_transactions", "{undo}");
    let rows = undo["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "rows of {undo}");
    assert_eq!(
        rows[0]["category_id"],
        Value::Null,
        "what the first row held"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(snapshot(&app, &token).await, before, "undo of set_category");
}

#[tokio::test]
async fn proposals_set_category_null_takes_the_category_off_and_the_undo_puts_it_back() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let food = group(&app, &token, "Food").await;
    let groceries = category(&app, &token, &food, "Groceries").await;
    let mut bought = entry(&checking, "Pelican Grocery", -1200);
    bought["category_id"] = json!(groceries);
    let bought = id(&app.api_made("/transactions", &token, bought).await);
    let mut before = snapshot(&app, &token).await;

    let action = json!({
        "type": "set_category", "transaction_ids": [bought], "category_id": null,
    });
    let (made, decision) = carried(&app, &token, action).await;
    assert_eq!(
        made["preview"]["summary"],
        "Remove the category from 1 transaction"
    );
    let taken = change(&made, &bought, "Category");
    assert_eq!(
        (&taken["before"], &taken["after"]),
        (&json!("Groceries"), &json!(null)),
        "{taken}"
    );
    let now = row(&app, &token, &bought).await;
    assert_eq!(now["category_id"], Value::Null, "category taken off");

    take_back(&app, &token, &decision["proposal"]["undo"]).await;
    let after = snapshot(&app, &token).await;
    let assigned = after["transactions"][0]["categorized_at"].as_str().unwrap();
    assert!(
        assigned
            >= before["transactions"][0]["categorized_at"]
                .as_str()
                .unwrap()
    );
    before["transactions"][0]["categorized_at"] = json!(assigned);
    assert_eq!(after, before, "undo of a removal");
}

#[tokio::test]
async fn proposals_merge_transactions_merges_the_pair_and_the_undo_splits_them_apart() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let kept = entered(&app, &token, &checking, "Lantern Cafe", -1250).await;
    let other = entered(&app, &token, &checking, "", -1250).await;
    entered(&app, &token, &checking, "Harbor Vet", -9900).await;
    let before = ledger(&app, &token).await;

    let action = json!({
        "type": "merge_transactions", "transaction_id": kept, "other_id": other,
    });
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    assert_eq!(preview["summary"], "Merge two transactions into one");
    assert_eq!(
        (&preview["affected"], &preview["skipped"]),
        (&json!(2), &json!(0)),
        "{preview}"
    );
    let absorbed = change(&made, &other, "Merged into");
    let into = format!("Lantern Cafe on {}", today());
    assert_eq!(
        (&absorbed["before"], &absorbed["after"]),
        (&json!(null), &json!(into)),
        "{absorbed}"
    );
    assert_eq!(absorbed["amount"], -1250, "{absorbed}");
    let stays = change(&made, &kept, "Kept");
    assert_eq!(stays["label"], "Lantern Cafe", "{stays}");

    let rows = listed(&app, &token).await;
    assert_eq!(rows.len(), 2, "one row fewer: {rows:?}");
    assert!(rows.iter().all(|row| row["id"] != other.as_str()));
    let merged = row(&app, &token, &kept).await;
    assert_eq!(merged["merged"]["count"], 1, "{merged}");
    assert_eq!(merged["merged"]["kind"], "merge", "{merged}");

    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "split_apart", "transaction_id": kept}),
        "undo of merge_transactions"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(ledger(&app, &token).await, before, "both rows again");
    let rows = listed(&app, &token).await;
    assert!(rows.iter().all(|row| row.get("merged").is_none()));
}

#[tokio::test]
async fn proposals_link_transfer_links_two_rows_and_the_undo_makes_them_plain_again() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let card = account(&app, &token, "Card").await;
    let out = entered(&app, &token, &checking, "Card Autopay", -42_000).await;
    let back = entered(&app, &token, &card, "Payment Thank You", 42_000).await;
    let before = ledger(&app, &token).await;

    let action = json!({"type": "link_transfer", "transaction_id": out, "other_id": back});
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    let summary = preview["summary"].as_str().unwrap();
    assert!(
        summary.starts_with("Link two transactions as one transfer between "),
        "summary: {summary}"
    );
    assert!(
        summary.contains("Checking") && summary.contains("Card"),
        "accounts in: {summary}"
    );
    assert_eq!(preview["affected"], 2, "{preview}");
    let leaving = change(&made, &out, "Payee");
    assert_eq!(
        (&leaving["before"], &leaving["after"]),
        (&json!("Card Autopay"), &json!("Transfer to Card")),
        "{leaving}"
    );
    let arriving = change(&made, &back, "Payee");
    assert_eq!(
        (&arriving["before"], &arriving["after"]),
        (
            &json!("Payment Thank You"),
            &json!("Transfer from Checking")
        ),
        "{arriving}"
    );

    let linked = row(&app, &token, &out).await;
    assert_eq!(linked["transfer_account_id"], card.as_str(), "{linked}");
    assert_eq!(linked["merged"]["kind"], "transfer", "{linked}");
    let other = row(&app, &token, &back).await;
    assert_eq!(other["transfer_account_id"], checking.as_str(), "{other}");

    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "split_apart", "transaction_id": out}),
        "undo of link_transfer"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(ledger(&app, &token).await, before, "two plain rows again");
}

#[tokio::test]
async fn proposals_create_transaction_enters_it_and_the_undo_deletes_it() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let animals = group(&app, &token, "Animals").await;
    let pets = category(&app, &token, &animals, "Pets").await;
    let before = snapshot(&app, &token).await;

    let mut visit = entry(&checking, "Harbor Vet", -4000);
    visit["category_id"] = json!(pets);
    let action = json!({"type": "create_transaction", "transaction": visit});
    let (made, decision) = carried(&app, &token, action).await;
    let preview = &made["preview"];
    assert_eq!(preview["summary"], "Add a transaction to Checking");
    assert_eq!(preview["affected"], 1, "{preview}");
    let new = json!({
        "id": "", "label": "Harbor Vet", "date": today(), "account": "Checking",
        "amount": -4000, "field": "New transaction", "before": null, "after": "Pets",
        "before_amount": null, "after_amount": null, "skipped": null,
    });
    assert_eq!(preview["rows"], json!([new]), "the one row");

    let rows = listed(&app, &token).await;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["payee_name"], "Harbor Vet");
    assert_eq!(rows[0]["amount"], -4000);
    assert_eq!(rows[0]["category_id"], pets.as_str());
    let undo = &decision["proposal"]["undo"];
    assert_eq!(
        undo,
        &json!({"type": "delete_transaction", "transaction_id": rows[0]["id"]}),
        "undo of create_transaction"
    );
    take_back(&app, &token, undo).await;
    assert_eq!(snapshot(&app, &token).await, before, "transaction deleted");
}

#[tokio::test]
async fn proposals_create_transaction_without_a_category_says_so_in_its_preview() {
    let (app, token) = started().await;
    let checking = account(&app, &token, "Checking").await;
    let visit = entry(&checking, "Harbor Vet", -4000);
    let action = json!({"type": "create_transaction", "transaction": visit});
    let made = proposed(&app, &token, action).await;
    let new = change(&made, "", "New transaction");
    assert_eq!(new["after"], "No category", "{new}");
    assert_eq!(listed(&app, &token).await.len(), 0, "nothing entered yet");
}

#[tokio::test]
async fn proposals_accept_inbox_takes_the_sure_suggestion_and_has_no_undo() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let bridge = worker(&app, false, Some(&model));
    app.set_bridge(bridge.clone());
    let checking = account(&app, &token, "Checking").await;
    let food = group(&app, &token, "Food").await;
    let groceries = category(&app, &token, &food, "Groceries").await;
    model.reply(
        "category_choice",
        json!({"category": groceries, "confidence": 92, "reason": "Looks like it"}),
    );
    let bought = entered(&app, &token, &checking, "Pelican Grocery", -1234).await;
    bridge.inbox().maintain(HOME, Utc::now()).await.unwrap();
    let inbox = app.api_get("/inbox", &token).await;
    let item = id(&inbox["items"][0]);
    assert_eq!(
        inbox["items"][0]["suggestion"]["confidence"], "high",
        "a sure suggestion: {inbox}"
    );

    let action = json!({"type": "accept_inbox", "item_ids": [item, "no-such-item"]});
    let made = proposed(&app, &token, action).await;
    let preview = &made["preview"];
    assert_eq!(preview["summary"], "Accept 1 inbox suggestion");
    assert_eq!(
        (&preview["affected"], &preview["skipped"]),
        (&json!(1), &json!(1)),
        "{preview}"
    );
    let taken = change(&made, &item, "Category");
    assert_eq!(
        (&taken["label"], &taken["before"], &taken["after"]),
        (&json!("Pelican Grocery"), &json!(null), &json!("Groceries")),
        "{taken}"
    );
    assert_eq!(skip(&made, "no-such-item"), "not_found");
    let waiting = row(&app, &token, &bought).await;
    assert_eq!(
        waiting["category_id"],
        Value::Null,
        "not filed by proposing"
    );

    let decision = approved(&app, &token, &id(&made)).await;
    assert_eq!(decision["proposal"]["state"], "applied", "{decision}");
    assert!(
        decision["proposal"]["undo"].is_null(),
        "no undo: {decision}"
    );
    let filed = row(&app, &token, &bought).await;
    assert_eq!(
        filed["category_id"],
        groceries.as_str(),
        "filed by approving"
    );
    let inbox = app.api_get("/inbox", &token).await;
    assert_eq!(inbox["items"], json!([]), "the item is answered");
}

#[tokio::test]
async fn proposals_accept_inbox_is_refused_on_a_server_without_an_inbox() {
    let (app, token) = started().await;
    let action = json!({"type": "accept_inbox", "item_ids": ["any-item"]});
    let data = Some(json!({"action": action, "note": ""}));
    let conflict = StatusCode::CONFLICT;
    let refused = app.api_refused(Method::POST, PROPOSALS, &token, data, conflict);
    assert_eq!(refused.await, "feature-disabled", "no inbox to accept from");
    let none = json!({"enabled": true, "pending": 0});
    assert_eq!(counts(&app, &token).await, none, "nothing stored");
}
