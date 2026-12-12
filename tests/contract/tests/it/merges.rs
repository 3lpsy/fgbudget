//! TransactionApi's merge methods: what may be the same purchase, merging two transactions
//! into one and splitting them apart again.

use crate::common::{UNKNOWN, account, category_id, days_ago, entry, ids, ledger, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    AccountApi, BackendError, MergeKind, MergeSource, Merged, ReconcileInput, Transaction,
    TransactionApi,
};

async fn entered(client: &Client, account_id: &str, payee: &str, amount: i64) -> Transaction {
    let input = entry(today(client), account_id, payee, None, amount);
    client.create_transaction(input).await.unwrap()
}

fn standing(count: u32, can_split: bool) -> Option<Merged> {
    Some(Merged {
        count,
        can_split,
        kind: MergeKind::Merge,
    })
}

#[tokio::test]
async fn contract_merge_candidates_offers_the_twin_and_a_near_miss_likeliest_first() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let cafe = entered(&client, &checking.id, "Lantern Cafe", -1250).await;
    let twin = entered(&client, &checking.id, "", -1250).await;
    let near = entry(
        days_ago(&client, 2),
        &checking.id,
        "Lantern Cafe",
        None,
        -1300,
    );
    let near = client.create_transaction(near).await.unwrap();
    // Too far off, money in, and another account: none of them is the same purchase.
    entered(&client, &checking.id, "Harbor Vet", -9900).await;
    entered(&client, &checking.id, "Lantern Cafe", 1250).await;
    entered(&client, &savings.id, "Lantern Cafe", -1250).await;

    let found = client.merge_candidates(&cafe.id).await.unwrap().items;
    let mut offered: Vec<&str> = found.iter().map(|c| c.transaction.id.as_str()).collect();
    offered.sort_unstable();
    let mut expected = vec![twin.id.as_str(), near.id.as_str()];
    expected.sort_unstable();
    assert_eq!(offered, expected, "{found:?}");
    assert!(found[0].score >= found[1].score, "{found:?}");
    assert!(found.iter().all(|c| (1..=100).contains(&c.score)));
    let of = |id: &str| found.iter().find(|c| c.transaction.id == id).unwrap();
    let same = of(&twin.id);
    assert_eq!(same.transaction, twin);
    assert_eq!(
        (
            same.source,
            same.amount_off,
            same.days_apart,
            same.counterpart
        ),
        (MergeSource::Manual, 0, 0, false)
    );
    let close = of(&near.id);
    assert_eq!((close.amount_off, close.days_apart), (50, 2));

    let reader = household.key("ada", true).await;
    let read = reader.merge_candidates(&twin.id).await.unwrap().items;
    assert_eq!(read.len(), 2, "{read:?}");
    let unknown = client.merge_candidates(UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let nobody = household.anonymous().merge_candidates(&cafe.id).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_merge_transactions_keeps_the_first_and_split_apart_brings_the_other_back() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let food = category_id(&client, "Food").await;
    let input = entry(
        today(&client),
        &checking.id,
        "Lantern Cafe",
        Some(food.as_str()),
        -1250,
    );
    let cafe = client.create_transaction(input).await.unwrap();
    let mut input = entry(today(&client), &checking.id, "", None, -1250);
    input.cleared = true;
    let twin = client.create_transaction(input).await.unwrap();
    assert_eq!((cafe.merged, twin.merged), (None, None));

    let reader = household.key("ada", true).await;
    let refused = reader.merge_transactions(&cafe.id, &twin.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let own = client.merge_transactions(&cafe.id, &cafe.id).await;
    let own = own.unwrap_err();
    assert!(matches!(own, BackendError::Invalid(_)), "{own:?}");

    let merged = client.merge_transactions(&cafe.id, &twin.id).await.unwrap();
    assert_eq!(
        (merged.id.as_str(), merged.merged),
        (cafe.id.as_str(), standing(1, true))
    );
    assert_eq!(
        (
            merged.payee_name.as_str(),
            merged.category_id.as_deref(),
            merged.amount
        ),
        ("Lantern Cafe", Some(food.as_str()), -1250)
    );
    assert!(merged.cleared);
    assert_eq!(ledger(&client).await, vec![merged]);
    // The absorbed one is gone until the merge is split apart.
    let gone = client.merge_transactions(&cafe.id, &twin.id).await;
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);

    let refused = reader.split_apart(&cafe.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let apart = client.split_apart(&cafe.id).await.unwrap();
    let restored = &apart.restored;
    assert_eq!(
        (
            restored.id.as_str(),
            restored.payee_name.as_str(),
            restored.amount
        ),
        (twin.id.as_str(), "", -1250)
    );
    assert!(restored.cleared && restored.merged.is_none());
    let kept = apart.kept.unwrap();
    assert_eq!(
        (kept.id.as_str(), kept.merged, kept.cleared),
        (cafe.id.as_str(), None, false)
    );
    let rows = ledger(&client).await;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.merged.is_none()));

    // Nothing is left to split, and the pair is not offered again.
    let again = client.split_apart(&cafe.id).await;
    assert_eq!(again.unwrap_err(), BackendError::NotFound);
    let unknown = client.split_apart(UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let found = client.merge_candidates(&twin.id).await.unwrap();
    assert_eq!(found.items, vec![]);
    // Merging the pair all the same is allowed.
    let merged = client.merge_transactions(&twin.id, &cafe.id).await.unwrap();
    assert_eq!(
        (merged.id.as_str(), merged.merged),
        (twin.id.as_str(), standing(1, true))
    );
    assert_eq!(ids(&ledger(&client).await), [twin.id.as_str()]);
}

#[tokio::test]
async fn contract_merge_refuses_two_directions_two_accounts_and_a_reconciled_one() {
    let (_household, client, _budget) = Household::with_budget().await;
    let wallet = account(&client, "Wallet", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let mut input = entry(today(&client), &wallet.id, "Harbor Vet", None, -500);
    input.cleared = true;
    let vet = client.create_transaction(input).await.unwrap();
    let twin = entered(&client, &wallet.id, "", -500).await;
    let refund = entered(&client, &wallet.id, "Harbor Vet", 500).await;
    let elsewhere = entered(&client, &savings.id, "Harbor Vet", -500).await;
    for other in [&refund, &elsewhere] {
        let refused = client.merge_transactions(&vet.id, &other.id).await;
        let refused = refused.unwrap_err();
        assert!(matches!(refused, BackendError::Invalid(_)), "{refused:?}");
    }
    let unknown = client.merge_transactions(&vet.id, UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    client.delete_transaction(&refund.id).await.unwrap();

    // Merged and then reconciled: the mark stays and says it cannot be split apart.
    client.merge_transactions(&vet.id, &twin.id).await.unwrap();
    let statement = ReconcileInput {
        statement_balance: -500,
    };
    let done = client.reconcile_account(&wallet.id, statement).await;
    assert_eq!(done.unwrap().reconciled_count, 1);
    let locked = ledger(&client).await;
    let locked = locked.iter().find(|row| row.id == vet.id).unwrap();
    assert_eq!(
        (locked.reconciled, locked.merged),
        (true, standing(1, false))
    );
    let refused = client.split_apart(&vet.id).await.unwrap_err();
    assert!(matches!(refused, BackendError::Conflict(_)), "{refused:?}");

    let late = entered(&client, &wallet.id, "Harbor Vet", -500).await;
    assert_eq!(
        client.merge_candidates(&late.id).await.unwrap().items,
        vec![]
    );
    for (id, other) in [(&vet.id, &late.id), (&late.id, &vet.id)] {
        let refused = client.merge_transactions(id, other).await.unwrap_err();
        assert!(matches!(refused, BackendError::Conflict(_)), "{refused:?}");
    }
}

#[tokio::test]
async fn contract_merge_offers_a_transfers_other_account_as_counterpart_and_merges_there() {
    let (_household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let mut input = entry(today(&client), &checking.id, "", None, -5000);
    input.transfer_account_id = Some(savings.id.clone());
    let transfer = client.create_transaction(input).await.unwrap();
    // The bank reports the arrival on its own: the same money as the transfer's other side.
    let arrival = entered(&client, &savings.id, "Deposit", 5000).await;

    let found = client.merge_candidates(&transfer.id).await.unwrap().items;
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].transaction.id, arrival.id);
    assert!(found[0].counterpart);
    assert_eq!((found[0].amount_off, found[0].days_apart), (0, 0));

    let merged = client.merge_transactions(&transfer.id, &arrival.id).await;
    let merged = merged.unwrap();
    assert_eq!(
        (merged.id.as_str(), merged.merged, merged.amount),
        (transfer.id.as_str(), standing(1, true), -5000)
    );
    let rows = ledger(&client).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| row.id != arrival.id));

    let apart = client.split_apart(&transfer.id).await.unwrap();
    assert_eq!(apart.restored.id, arrival.id);
    assert_eq!(apart.restored.transfer_account_id, None);
    assert_eq!(ledger(&client).await.len(), 3);
}
