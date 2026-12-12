//! The bulk calls: one change to many transactions, undone by its own answer, and one
//! answer to many inbox items a bank sync brought.

use std::time::Duration;

use crate::common::{UNKNOWN, account, category_id, days_ago, entry, ledger, today};
use fgbudget_bridge_fixtures::{FakeModel, bank_account, bank_transaction};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    AccountApi, BackendError, BankLinkInput, BankTokenInput, BulkAction, BulkInput, InboxApi,
    InboxBulkAction, InboxBulkInput, InboxKind, ReconcileInput, Skipped, Transaction,
    TransactionApi, TransactionQuery, done_words,
};
use serde_json::json;

async fn entered(client: &Client, account_id: &str, payee: &str, amount: i64) -> Transaction {
    let input = entry(today(client), account_id, payee, None, amount);
    client.create_transaction(input).await.unwrap()
}

fn of(ids: &[&str], action: BulkAction) -> BulkInput {
    BulkInput {
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        filter: None,
        action,
    }
}

fn skipped(id: &str, reason: &str) -> Skipped {
    Skipped {
        id: id.to_owned(),
        reason: reason.to_owned(),
    }
}

async fn row(client: &Client, id: &str) -> Transaction {
    let rows = ledger(client).await;
    rows.into_iter().find(|row| row.id == id).unwrap()
}

#[tokio::test]
async fn contract_bulk_categorize_skips_what_it_may_not_touch_and_restore_undoes_it() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let wallet = account(&client, "Wallet", 0).await;
    let food = category_id(&client, "Food").await;
    let one = entered(&client, &checking.id, "Lantern Cafe", -1250).await;
    let two = entered(&client, &checking.id, "Lantern Cafe", -800).await;
    let mut moved = entry(today(&client), &checking.id, "", None, -5000);
    moved.transfer_account_id = Some(savings.id.clone());
    let moved = client.create_transaction(moved).await.unwrap();
    let mut settled = entry(today(&client), &wallet.id, "Harbor Vet", None, -500);
    settled.cleared = true;
    let settled = client.create_transaction(settled).await.unwrap();
    let statement = ReconcileInput {
        statement_balance: -500,
    };
    client
        .reconcile_account(&wallet.id, statement)
        .await
        .unwrap();

    let filed = BulkAction::SetCategory {
        category_id: Some(food.clone()),
    };
    let ids = [
        one.id.as_str(),
        two.id.as_str(),
        moved.id.as_str(),
        settled.id.as_str(),
        UNKNOWN,
    ];
    let done = client.bulk_transactions(of(&ids, filed.clone())).await;
    let done = done.unwrap();
    assert_eq!(done.applied, 2, "{done:?}");
    let mut left = done.skipped.clone();
    left.sort_by(|a, b| a.reason.cmp(&b.reason));
    assert_eq!(
        left,
        [
            skipped(UNKNOWN, "not_found"),
            skipped(&settled.id, "reconciled"),
            skipped(&moved.id, "transfer")
        ]
    );
    assert_eq!(
        done_words("Categorized", done.applied, &left),
        "Categorized 2, skipped 3 (1 no longer there, 1 reconciled, 1 transfer)"
    );
    assert_eq!(done.previous.len(), 2);
    assert!(
        done.previous
            .iter()
            .all(|before| before.category_id.is_none() && !before.cleared)
    );
    let shared = done.common_payee.clone().unwrap();
    assert_eq!(shared.name, "Lantern Cafe");
    assert_eq!(Some(shared.id), one.payee_id);
    let now = row(&client, &one.id).await;
    assert_eq!(now.category_id.as_ref(), Some(&food));
    assert!(!now.needs_category);

    // Sent twice it answers the same; the undo writes the old fields back.
    let again = client.bulk_transactions(of(&ids, filed)).await.unwrap();
    assert_eq!(again.applied, 2);
    let undo = BulkAction::Restore {
        rows: done.previous.clone(),
    };
    let back = client.bulk_transactions(of(&[], undo)).await.unwrap();
    assert_eq!((back.applied, back.previous.len()), (2, 0));
    assert_eq!(row(&client, &one.id).await.category_id, None);
    assert_eq!(row(&client, &two.id).await.category_id, None);

    let bad = BulkAction::SetCategory {
        category_id: Some(UNKNOWN.to_owned()),
    };
    let refused = client.bulk_transactions(of(&[&one.id], bad)).await;
    assert!(
        matches!(refused, Err(BackendError::Invalid(_))),
        "{refused:?}"
    );
    let reader = household.key("ada", true).await;
    let read_only = reader
        .bulk_transactions(of(&[&one.id], BulkAction::Delete))
        .await;
    assert_eq!(read_only.unwrap_err(), BackendError::Forbidden);
    let nobody = household.anonymous();
    let anonymous = nobody
        .bulk_transactions(of(&[&one.id], BulkAction::Delete))
        .await;
    assert_eq!(anonymous.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_bulk_by_filter_sets_payee_and_cleared_and_deletes() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let one = entered(&client, &checking.id, "LANTERN 0412", -1250).await;
    let two = entered(&client, &checking.id, "LANTERN 0413", -800).await;
    let other = entered(&client, &savings.id, "Harbor Vet", -9900).await;

    let in_checking = TransactionQuery {
        account_id: Some(checking.id.clone()),
        ..TransactionQuery::default()
    };
    let by_filter = |action| BulkInput {
        ids: Vec::new(),
        filter: Some(in_checking.clone()),
        action,
    };
    let named = BulkAction::SetPayee {
        payee_name: "Lantern Cafe".to_owned(),
    };
    let done = client.bulk_transactions(by_filter(named)).await.unwrap();
    assert_eq!((done.applied, done.skipped.len()), (2, 0), "{done:?}");
    assert_eq!(done.common_payee, None);
    let now = row(&client, &one.id).await;
    assert_eq!(now.payee_name, "Lantern Cafe");
    assert_eq!(now.payee_id, row(&client, &two.id).await.payee_id);
    assert_ne!(Some(&done.previous[0].payee_id), Some(&now.payee_id));

    let cleared = BulkAction::SetCleared { cleared: true };
    let done = client.bulk_transactions(by_filter(cleared)).await.unwrap();
    assert_eq!(done.applied, 2);
    assert!(row(&client, &one.id).await.cleared && !row(&client, &other.id).await.cleared);

    let both = BulkInput {
        ids: vec![one.id.clone()],
        filter: Some(in_checking.clone()),
        action: BulkAction::Delete,
    };
    let refused = client.bulk_transactions(both).await;
    assert!(
        matches!(refused, Err(BackendError::Invalid(_))),
        "{refused:?}"
    );

    let gone = client
        .bulk_transactions(by_filter(BulkAction::Delete))
        .await;
    let gone = gone.unwrap();
    assert_eq!((gone.applied, gone.previous.len()), (2, 0));
    let left = ledger(&client).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, other.id);
}

/// Asks for the counts until `total` items wait: a requested sync runs on in the background.
async fn waiting(client: &Client, total: u32) {
    for _ in 0..200 {
        if client.inbox_counts().await.unwrap().total == total {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the inbox never held {total} items");
}

async fn synced(client: &Client, bank: &fgbudget_bridge_fixtures::FakeBank, payees: &[&str]) {
    let checking = account(client, "Checking", 0).await;
    let token = BankTokenInput {
        setup_token: bank.token(),
    };
    let made = client.connect_bank(token).await.unwrap();
    let day = days_ago(client, 1).to_string();
    let rows = payees.iter().enumerate().map(|(index, payee)| {
        bank_transaction(&format!("T-{index}"), &day, &format!("-1{index}.00"), payee)
    });
    let offered = bank_account("ACT-1", "Everyday Checking", "88.00", rows.collect());
    bank.set_accounts(vec![offered]);
    let link = BankLinkInput {
        account_id: checking.id.clone(),
        external_name: "Everyday Checking".to_owned(),
        sync_start: Some(days_ago(client, 7)),
    };
    client
        .link_bank_account(&made.id, "ACT-1", link)
        .await
        .unwrap();
    client.sync_bank().await.unwrap();
    waiting(client, u32::try_from(payees.len()).unwrap()).await;
}

fn says(model: &FakeModel, category: &str, confidence: u8) {
    let reply = json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
    model.reply("category_choice", reply);
}

#[tokio::test]
async fn contract_bulk_inbox_categorizes_dismisses_and_the_items_stay_away() {
    let (_household, client, bank, model) = Household::with_bridge().await;
    let food = category_id(&client, "Food").await;
    says(&model, &food, 40);
    let payees = [
        "Pelican Grocery",
        "Harbor Vet",
        "Lantern Cafe",
        "Tidewater Books",
    ];
    synced(&client, &bank, &payees).await;
    let inbox = client.inbox().await.unwrap();
    let id_of = |payee: &str| {
        let item = inbox
            .items
            .iter()
            .find(|item| item.transaction.payee_name == payee);
        item.unwrap().id.clone()
    };
    assert!(
        inbox
            .items
            .iter()
            .all(|item| matches!(item.kind, InboxKind::Categorize { .. }))
    );

    // Unsure suggestions: a batch accept takes none of them, and says why.
    let all: Vec<String> = inbox.items.iter().map(|item| item.id.clone()).collect();
    let accept = InboxBulkInput {
        ids: all.clone(),
        action: InboxBulkAction::Accept { always: false },
    };
    let none = client.bulk_inbox(accept).await.unwrap();
    assert_eq!(
        (none.applied, none.skipped.len(), none.counts.total),
        (0, 4, 4)
    );
    assert!(none.skipped.iter().all(|row| row.reason == "no_suggestion"));

    let filed = InboxBulkInput {
        ids: vec![
            id_of("Pelican Grocery"),
            id_of("Lantern Cafe"),
            UNKNOWN.to_owned(),
        ],
        action: InboxBulkAction::Categorize {
            category_id: food.clone(),
            always: false,
        },
    };
    let done = client.bulk_inbox(filed).await.unwrap();
    assert_eq!((done.applied, done.counts.total), (2, 2), "{done:?}");
    assert_eq!(done.skipped, [skipped(UNKNOWN, "not_found")]);
    let rows = ledger(&client).await;
    let filed_rows = rows
        .iter()
        .filter(|row| row.category_id.as_ref() == Some(&food));
    assert_eq!(filed_rows.count(), 2);

    let misfit = InboxBulkInput {
        ids: vec![id_of("Harbor Vet")],
        action: InboxBulkAction::KeepBoth,
    };
    let misfit = client.bulk_inbox(misfit).await.unwrap();
    assert_eq!(
        misfit.skipped,
        [skipped(&id_of("Harbor Vet"), "wrong_kind")]
    );

    let dismiss = InboxBulkInput {
        ids: vec![id_of("Harbor Vet"), id_of("Tidewater Books")],
        action: InboxBulkAction::Dismiss,
    };
    let done = client.bulk_inbox(dismiss).await.unwrap();
    assert_eq!((done.applied, done.counts.total), (2, 0), "{done:?}");
    let vet = rows
        .iter()
        .find(|row| row.payee_name == "Harbor Vet")
        .unwrap();
    assert_eq!(row(&client, &vet.id).await.category_id, None);

    // A transaction filed from the list closes its item too; here a later look finds none.
    let inbox = client.inbox().await.unwrap();
    assert_eq!((inbox.items.len(), inbox.counts.total), (0, 0));
}
