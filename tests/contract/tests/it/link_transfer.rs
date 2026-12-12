//! TransactionApi's link: two plain transactions of two accounts become the halves of one
//! transfer, both stay, and a split-apart makes them two again.

use crate::common::{UNKNOWN, account, entry, ledger, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{BackendError, MergeKind, Merged, Transaction, TransactionApi};

async fn entered(client: &Client, account_id: &str, payee: &str, amount: i64) -> Transaction {
    let input = entry(today(client), account_id, payee, None, amount);
    client.create_transaction(input).await.unwrap()
}

fn linked() -> Option<Merged> {
    Some(Merged {
        count: 1,
        can_split: true,
        kind: MergeKind::Transfer,
    })
}

async fn row(client: &Client, id: &str) -> Transaction {
    let rows = ledger(client).await;
    rows.into_iter().find(|row| row.id == id).unwrap()
}

/// The ids offered for `id` as the other half of a transfer.
async fn twins(client: &Client, id: &str) -> Vec<String> {
    let found = client.merge_candidates(id).await.unwrap().items;
    let halves = found.into_iter().filter(|c| c.link == MergeKind::Transfer);
    halves.map(|c| c.transaction.id).collect()
}

#[tokio::test]
async fn contract_link_transfer_offers_the_twin_links_both_halves_and_split_apart_undoes_it() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let card = account(&client, "Card", 0).await;
    let out = entered(&client, &checking.id, "Card payment", -25_000).await;
    let arrival = entered(&client, &card.id, "Payment received", 25_000).await;
    // Money the same way in the other account is no half of a transfer.
    entered(&client, &card.id, "Lantern Cafe", -25_000).await;

    let found = client.merge_candidates(&out.id).await.unwrap().items;
    assert_eq!(found.len(), 1, "{found:?}");
    let twin = &found[0];
    assert_eq!(twin.transaction, arrival);
    assert_eq!(
        (
            twin.link,
            twin.amount_off,
            twin.days_apart,
            twin.counterpart
        ),
        (MergeKind::Transfer, 0, 0, false)
    );
    assert!((1..=100).contains(&twin.score), "{twin:?}");
    assert_eq!(
        twins(&client, &arrival.id).await,
        std::slice::from_ref(&out.id)
    );

    let reader = household.key("ada", true).await;
    assert_eq!(
        twins(&reader, &out.id).await,
        std::slice::from_ref(&arrival.id)
    );
    let refused = reader.link_transfer(&out.id, &arrival.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);

    let half = client.link_transfer(&out.id, &arrival.id).await.unwrap();
    assert_eq!(
        (
            half.id.as_str(),
            half.payee_id.as_deref(),
            half.transfer_account_id.as_deref(),
            half.merged
        ),
        (out.id.as_str(), None, Some(card.id.as_str()), linked())
    );
    assert_eq!(row(&client, &out.id).await, half);
    let other = row(&client, &arrival.id).await;
    assert_eq!(
        (
            other.transfer_account_id.as_deref(),
            other.merged,
            other.amount
        ),
        (Some(checking.id.as_str()), linked(), 25_000)
    );
    assert_eq!(half.amount, -25_000);
    assert_eq!(ledger(&client).await.len(), 3);
    assert_eq!(twins(&client, &out.id).await, Vec::<String>::new());

    // Asked on the other half: the half the link was asked on is the one kept.
    let refused = reader.split_apart(&arrival.id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Forbidden);
    let apart = client.split_apart(&arrival.id).await.unwrap();
    assert_eq!(apart.kept.as_ref(), Some(&out));
    assert_eq!(apart.restored, arrival);
    for id in [&out.id, &arrival.id] {
        let plain = row(&client, id).await;
        assert!(!plain.is_transfer() && plain.merged.is_none(), "{plain:?}");
    }
    assert_eq!(ledger(&client).await.len(), 3);

    // Said to be two: not offered again, and nothing is left to split.
    assert_eq!(twins(&client, &out.id).await, Vec::<String>::new());
    assert_eq!(twins(&client, &arrival.id).await, Vec::<String>::new());
    let again = client.split_apart(&out.id).await;
    assert_eq!(again.unwrap_err(), BackendError::NotFound);
    // Linking the pair all the same is allowed.
    let half = client.link_transfer(&arrival.id, &out.id).await.unwrap();
    assert_eq!(
        (half.id.as_str(), half.merged),
        (arrival.id.as_str(), linked())
    );
}

#[tokio::test]
async fn contract_link_transfer_refuses_one_account_one_direction_and_a_transfer() {
    let (household, client, _budget) = Household::with_budget().await;
    let checking = account(&client, "Checking", 0).await;
    let card = account(&client, "Card", 0).await;
    let savings = account(&client, "Savings", 0).await;
    let out = entered(&client, &checking.id, "Card payment", -25_000).await;
    let refund = entered(&client, &checking.id, "Card refund", 25_000).await;
    let also_out = entered(&client, &card.id, "Lantern Cafe", -25_000).await;
    let mut moved = entry(today(&client), &savings.id, "", None, -25_000);
    moved.transfer_account_id = Some(card.id.clone());
    let moved = client.create_transaction(moved).await.unwrap();
    let before = ledger(&client).await;

    // Itself, the same account, money the same way, and a transfer that already stands.
    let pairs = [
        (&out, &out),
        (&out, &refund),
        (&out, &also_out),
        (&refund, &moved),
    ];
    for (one, other) in pairs {
        let refused = client.link_transfer(&one.id, &other.id).await.unwrap_err();
        assert!(
            matches!(refused, BackendError::Invalid(_)),
            "{} with {}: {refused:?}",
            one.payee_name,
            other.payee_name
        );
    }
    let unknown = client.link_transfer(&out.id, UNKNOWN).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let unknown = client.link_transfer(UNKNOWN, &out.id).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);
    let nobody = household.anonymous();
    let nobody = nobody.link_transfer(&out.id, &refund.id).await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
    assert_eq!(ledger(&client).await, before);
}
