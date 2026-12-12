//! AccountApi: opening, editing, closing and reconciling accounts, and the bank links the
//! server does not serve yet.

use crate::common::{UNKNOWN, account, entry, ledger, listed, listed_account, today};
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    Account, AccountApi, AccountInput, AccountKind, AccountPatch, AccountSync, BackendError,
    CloseAccountInput, ReconcileInput, Reconciliation, SyncState, TransactionApi, TransactionQuery,
};

fn opening(name: &str, kind: AccountKind, on_budget: bool, starting_balance: i64) -> AccountInput {
    AccountInput {
        name: name.to_owned(),
        kind,
        on_budget,
        starting_balance,
    }
}

fn into(account_id: Option<&str>) -> CloseAccountInput {
    CloseAccountInput {
        transfer_account_id: account_id.map(str::to_owned),
    }
}

fn statement(statement_balance: i64) -> ReconcileInput {
    ReconcileInput { statement_balance }
}

#[tokio::test]
async fn contract_create_account_answers_what_accounts_then_lists() {
    let (_household, client, _budget) = Household::with_budget().await;
    assert_eq!(client.accounts().await.unwrap(), vec![]);
    let brokerage = opening("Brokerage", AccountKind::Investment, false, 0);
    let brokerage = client.create_account(brokerage).await.unwrap();
    let wallet = opening(" Wallet ", AccountKind::Cash, true, 4000);
    let wallet = client.create_account(wallet).await.unwrap();

    let expected = Account {
        id: wallet.id.clone(),
        name: "Wallet".to_owned(),
        kind: AccountKind::Cash,
        on_budget: true,
        closed: false,
        balance: 4000,
        cleared_balance: 4000,
        uncleared_count: 0,
        pending_count: 0,
        last_reconciled: None,
        updated: Some(today(&client)),
        sync: AccountSync {
            state: SyncState::Manual,
            connection_id: None,
            last_sync_at: None,
            message: None,
            bank_balance: None,
            bank_balance_at: None,
            difference: None,
            institution: None,
        },
    };
    assert_eq!(wallet, expected);
    assert_eq!(brokerage.name, "Brokerage");
    assert_eq!(brokerage.kind, AccountKind::Investment);
    assert!(!brokerage.on_budget && brokerage.balance == 0);
    assert_eq!(brokerage.updated, None);

    // On budget first, whichever was opened first, each as its create answered it.
    assert_eq!(client.accounts().await.unwrap(), vec![wallet, brokerage]);
}

#[tokio::test]
async fn contract_create_account_starting_balance_is_its_first_transaction() {
    let (_household, client, _budget) = Household::with_budget().await;
    let wallet = opening("Wallet", AccountKind::Cash, true, 4000);
    let wallet = client.create_account(wallet).await.unwrap();
    let rows = ledger(&client).await;
    assert_eq!(rows.len(), 1);
    let first = &rows[0];
    assert_eq!(first.account_id, wallet.id);
    assert_eq!(first.account_name, "Wallet");
    assert_eq!(first.amount, 4000);
    assert_eq!(first.date, today(&client));
    assert!(first.cleared && !first.reconciled);
    assert_eq!(first.category_name.as_deref(), Some("Starting Balances"));
}

#[tokio::test]
async fn contract_create_account_refuses_a_blank_name_and_who_may_not_write() {
    let (household, client, _budget) = Household::with_budget().await;
    let blank = opening("   ", AccountKind::Checking, true, 0);
    let blank = client.create_account(blank).await.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");

    let reader = household.key("ada", true).await;
    let wallet = opening("Wallet", AccountKind::Cash, true, 0);
    let refused = reader.create_account(wallet.clone()).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let nobody = household.anonymous();
    let refused = nobody.create_account(wallet).await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
    let refused = household.anonymous().accounts().await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
    assert_eq!(client.accounts().await.unwrap(), vec![]);
}

#[tokio::test]
async fn contract_update_account_changes_only_what_the_patch_names() {
    let (_household, client, _budget) = Household::with_budget().await;
    account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 2500).await;

    let patch = AccountPatch {
        name: Some(" Rainy Day ".to_owned()),
        kind: Some(AccountKind::Savings),
        on_budget: Some(false),
    };
    client.update_account(&savings.id, patch).await.unwrap();
    let row = listed_account(&client, &savings.id).await;
    assert_eq!(row.name, "Rainy Day");
    assert_eq!(row.kind, AccountKind::Savings);
    assert!(!row.on_budget);
    assert_eq!(row.balance, 2500);

    let patch = AccountPatch {
        on_budget: Some(true),
        ..AccountPatch::default()
    };
    client.update_account(&savings.id, patch).await.unwrap();
    let row = listed_account(&client, &savings.id).await;
    assert_eq!(row.name, "Rainy Day");
    assert_eq!(row.kind, AccountKind::Savings);
    assert!(row.on_budget);
}

#[tokio::test]
async fn contract_update_account_refuses_a_taken_name_a_blank_one_and_an_unknown_id() {
    let (household, client, _budget) = Household::with_budget().await;
    account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let renamed = |name: &str| AccountPatch {
        name: Some(name.to_owned()),
        ..AccountPatch::default()
    };

    let taken = client
        .update_account(&savings.id, renamed("checking"))
        .await;
    let taken = taken.unwrap_err();
    assert!(matches!(taken, BackendError::Conflict(_)), "{taken:?}");
    let blank = client.update_account(&savings.id, renamed("")).await;
    let blank = blank.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    let unknown = client.update_account(UNKNOWN, renamed("Nowhere")).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.update_account(&savings.id, renamed("Pot")).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert_eq!(listed_account(&client, &savings.id).await.name, "Savings");
}

#[tokio::test]
async fn contract_close_account_moves_its_balance_and_reopen_account_opens_it_again() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 2500).await;

    let target = into(Some(checking.id.as_str()));
    client.close_account(&savings.id, target).await.unwrap();
    let closed = listed_account(&client, &savings.id).await;
    assert!(closed.closed);
    assert_eq!(closed.balance, 0);
    assert_eq!(listed_account(&client, &checking.id).await.balance, 2500);
    let query = TransactionQuery {
        account_id: Some(checking.id.clone()),
        ..TransactionQuery::default()
    };
    let moved = listed(&client, query).await;
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].amount, 2500);
    assert_eq!(moved[0].payee_name, "Transfer from Savings");
    assert_eq!(moved[0].transfer_account_id, Some(savings.id.clone()));
    assert_eq!(moved[0].date, today(&client));
    // As in Actual, the closed account's side is cleared and the other half starts uncleared.
    assert!(!moved[0].cleared);
    let query = TransactionQuery {
        account_id: Some(savings.id.clone()),
        ..TransactionQuery::default()
    };
    let left = listed(&client, query).await;
    assert_eq!((left[0].amount, left[0].cleared), (-2500, true));

    client.reopen_account(&savings.id).await.unwrap();
    assert!(!listed_account(&client, &savings.id).await.closed);
    // An open account stays as it is.
    client.reopen_account(&savings.id).await.unwrap();
    assert!(!listed_account(&client, &savings.id).await.closed);
}

#[tokio::test]
async fn contract_close_account_deletes_one_that_was_never_used() {
    let (_household, client, _budget) = Household::with_budget().await;
    let kept = account(&client, "Checking", 0).await;
    let unused = account(&client, "Unused", 0).await;
    client.close_account(&unused.id, into(None)).await.unwrap();
    assert_eq!(client.accounts().await.unwrap(), vec![kept]);
}

#[tokio::test]
async fn contract_close_account_refuses_a_balance_with_nowhere_to_go() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 100).await;
    let savings = account(&client, "Savings", 2500).await;

    let alone = client.close_account(&savings.id, into(None)).await;
    let alone = alone.unwrap_err();
    assert!(matches!(alone, BackendError::Conflict(_)), "{alone:?}");
    let itself = into(Some(savings.id.as_str()));
    let itself = client.close_account(&savings.id, itself).await.unwrap_err();
    assert!(matches!(itself, BackendError::Invalid(_)), "{itself:?}");
    let nowhere = client.close_account(&savings.id, into(Some(UNKNOWN))).await;
    assert_eq!(nowhere.unwrap_err(), BackendError::NotFound);
    let unknown = client.close_account(UNKNOWN, into(None)).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.close_account(&savings.id, into(None)).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    assert!(!listed_account(&client, &savings.id).await.closed);

    // A balance cannot go to a closed account.
    let target = into(Some(checking.id.as_str()));
    client.close_account(&savings.id, target).await.unwrap();
    let target = into(Some(savings.id.as_str()));
    let closed = client
        .close_account(&checking.id, target)
        .await
        .unwrap_err();
    assert!(matches!(closed, BackendError::Invalid(_)), "{closed:?}");
}

#[tokio::test]
async fn contract_reopen_account_of_an_unknown_id_is_not_found() {
    let (household, client, _budget) = Household::with_budget().await;
    let unknown = client.reopen_account(UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.reopen_account(UNKNOWN).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
}

#[tokio::test]
async fn contract_reconcile_account_locks_what_cleared_and_adds_the_difference() {
    let (_household, client, _budget) = Household::with_budget().await;
    let wallet = account(&client, "Wallet", 4000).await;

    let done = client.reconcile_account(&wallet.id, statement(4500)).await;
    let expected = Reconciliation {
        reconciled_count: 1,
        adjustment: 500,
    };
    assert_eq!(done.unwrap(), expected);
    let row = listed_account(&client, &wallet.id).await;
    assert_eq!((row.balance, row.cleared_balance), (4500, 4500));
    assert_eq!(row.last_reconciled, Some(today(&client)));
    let rows = ledger(&client).await;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.reconciled));

    // A statement that already matches locks nothing more and adjusts nothing.
    let again = client.reconcile_account(&wallet.id, statement(4500)).await;
    let expected = Reconciliation {
        reconciled_count: 0,
        adjustment: 0,
    };
    assert_eq!(again.unwrap(), expected);
    assert_eq!(ledger(&client).await.len(), 2);
}

#[tokio::test]
async fn contract_reconciled_transaction_is_locked_against_update_and_delete() {
    let (_household, client, _budget) = Household::with_budget().await;
    let wallet = account(&client, "Wallet", 4000).await;
    let done = client.reconcile_account(&wallet.id, statement(4000)).await;
    assert_eq!(done.unwrap().reconciled_count, 1);
    let locked = ledger(&client).await.remove(0);

    let edit = entry(today(&client), &wallet.id, "", None, 1);
    let refused = client.update_transaction(&locked.id, edit).await;
    let refused = refused.unwrap_err();
    assert!(matches!(refused, BackendError::Conflict(_)), "{refused:?}");
    let refused = client.delete_transaction(&locked.id).await.unwrap_err();
    assert!(matches!(refused, BackendError::Conflict(_)), "{refused:?}");
    assert_eq!(ledger(&client).await, vec![locked]);
}

#[tokio::test]
async fn contract_reconcile_account_of_an_unknown_id_is_not_found() {
    let (household, client, _budget) = Household::with_budget().await;
    let unknown = client.reconcile_account(UNKNOWN, statement(100)).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let reader = household.key("ada", true).await;
    let refused = reader.reconcile_account(UNKNOWN, statement(100)).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
}
