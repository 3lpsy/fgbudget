use fgbudget_actual_orm::message_crdt;
use fgbudget_actual_queries::{RegisterOrder, register_page, transaction};
use fgbudget_sync_core::Message;
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};

use super::{
    ACCOUNT, Budget, Change, FOOD, GENERAL, NODE, NOW, TransactionFilter, Value, ledger,
    of_category, row, text,
};

fn update(id: &str, column: &str, value: Value) -> Change {
    Change::Update {
        table: "transactions".to_owned(),
        id: id.to_owned(),
        columns: vec![(column.to_owned(), value)],
    }
}

async fn emit(budget: &Budget, change: Change, now: u64) -> Vec<Message> {
    budget
        .emit(&[change], now)
        .await
        .unwrap()
        .commit()
        .await
        .unwrap()
}

async fn stamp(budget: &Budget, id: &str) -> Option<String> {
    transaction(budget.db(), id)
        .await
        .unwrap()
        .unwrap()
        .categorized_at
}

#[tokio::test]
async fn a_category_assignment_survives_rewrites_and_tracks_only_live_split_parts() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let original = stamp(&budget, "split").await.unwrap();
    let sent = emit(
        &budget,
        update("split-b", "category", text(GENERAL)),
        NOW + 1000,
    )
    .await;
    let expected = sent.last().unwrap().timestamp.to_string()[..24].to_owned();
    assert_ne!(original, expected);
    assert_eq!(stamp(&budget, "split").await, Some(expected.clone()));
    emit(
        &budget,
        update("split-b", "notes", text("amended")),
        NOW + 2000,
    )
    .await;
    emit(
        &budget,
        update("split-b", "category", text(GENERAL)),
        NOW + 3000,
    )
    .await;
    assert_eq!(stamp(&budget, "split").await, Some(expected));
    emit(
        &budget,
        update("split-b", "tombstone", Value::Number(1.0)),
        NOW + 4000,
    )
    .await;
    assert_eq!(stamp(&budget, "split").await, Some(original));
}

#[tokio::test]
async fn the_first_real_local_assignment_to_an_uploaded_row_is_synced_with_its_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let id = "snapshot";
    emit(
        &budget,
        row(id, 20_250_102.0, -500.0, None, None, &[]),
        NOW + 1000,
    )
    .await;
    message_crdt::Entity::delete_many()
        .filter(message_crdt::Column::Row.eq(id))
        .exec(budget.db())
        .await
        .unwrap();
    emit(&budget, update(id, "acct", text(ACCOUNT)), NOW + 1500).await;
    let change = update(id, "category", text(FOOD));
    let attempted = budget
        .emit(std::slice::from_ref(&change), NOW + 2000)
        .await
        .unwrap();
    assert_eq!(attempted.messages().len(), 2);
    drop(attempted);
    assert_eq!(stamp(&budget, id).await, None);
    let sent = emit(&budget, change, NOW + 3000).await;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].value, Value::Null);
    assert_eq!(sent[1].value, text(FOOD));
    let expected = sent[1].timestamp.to_string()[..24].to_owned();
    assert_eq!(stamp(&budget, id).await, Some(expected.clone()));

    // An independent peer with that same starting snapshot learns the same assignment.
    let peer_dir = tempfile::tempdir().unwrap();
    let peer = ledger(peer_dir.path()).await;
    emit(
        &peer,
        row(id, 20_250_102.0, -500.0, None, None, &[]),
        NOW + 1000,
    )
    .await;
    message_crdt::Entity::delete_many()
        .filter(message_crdt::Column::Row.eq(id))
        .exec(peer.db())
        .await
        .unwrap();
    peer.apply(&sent, NOW + 3000).await.unwrap();
    assert_eq!(stamp(&peer, id).await, Some(expected.clone()));
    assert_eq!(peer.apply(&sent, NOW + 3100).await.unwrap().duplicates, 2);
    let unrelated = Message {
        timestamp: fgbudget_hlc::Timestamp::new(NOW + 4000, 0, NODE.parse().unwrap()).unwrap(),
        dataset: "transactions".into(),
        row: id.into(),
        column: "notes".into(),
        value: text("note"),
    };
    peer.apply(&[unrelated], NOW + 4000).await.unwrap();
    assert_eq!(stamp(&peer, id).await, Some(expected));

    // A rewrite in an old snapshot gives no evidence for when the original category was set.
    message_crdt::Entity::delete_many()
        .filter(message_crdt::Column::Row.eq(id))
        .exec(budget.db())
        .await
        .unwrap();
    emit(&budget, update(id, "acct", text(ACCOUNT)), NOW + 4500).await;
    let same = emit(&budget, update(id, "category", text(FOOD)), NOW + 5000).await;
    assert_eq!(same.len(), 1);
    assert_eq!(stamp(&budget, id).await, None);
    emit(&budget, update(id, "category", text(GENERAL)), NOW + 6000).await;
    assert!(stamp(&budget, id).await.is_some());
    emit(&budget, update(id, "category", Value::Null), NOW + 7000).await;
    assert_eq!(stamp(&budget, id).await, None);
}

#[tokio::test]
async fn register_orders_the_filtered_ledger_across_pages_and_puts_unknown_times_last() {
    use RegisterOrder::{
        AmountAsc, AmountDesc, CategorizedAsc, CategorizedDesc, DateAsc, DateDesc,
    };
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    emit(
        &budget,
        row("a-unknown", 20_250_101.0, -500.0, None, None, &[]),
        NOW + 1000,
    )
    .await;
    emit(
        &budget,
        row("z-unknown", 20_250_102.0, -500.0, None, None, &[]),
        NOW + 2000,
    )
    .await;
    emit(
        &budget,
        update("market-oct", "category", text(GENERAL)),
        NOW + 3000,
    )
    .await;
    let db = budget.db();
    let filter = TransactionFilter {
        account: Some(ACCOUNT.into()),
        ..Default::default()
    };
    for order in [
        AmountAsc,
        AmountDesc,
        CategorizedAsc,
        CategorizedDesc,
        DateAsc,
        DateDesc,
    ] {
        let all = register_page(db, &filter, order, 100, None).await.unwrap();
        assert_eq!(all.transactions.len(), 7);
        let mut after = None;
        let mut ids = Vec::new();
        for _ in 0..8 {
            let page = register_page(db, &filter, order, 1, after.as_deref())
                .await
                .unwrap();
            ids.extend(page.transactions.into_iter().map(|tx| tx.id));
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        let expected: Vec<_> = all.transactions.iter().map(|tx| tx.id.clone()).collect();
        assert_eq!(ids, expected, "{order:?}");
        match order {
            AmountAsc => assert_eq!(ids[0], "split"),
            AmountDesc => assert_eq!(ids[0], "a-unknown"),
            CategorizedDesc | CategorizedAsc => {
                assert_eq!(&ids[5..], ["a-unknown", "z-unknown"]);
                if order == CategorizedDesc {
                    assert_eq!(ids[0], "market-oct");
                }
            }
            DateAsc => assert_eq!(ids[0], "a-unknown"),
            DateDesc => assert_eq!(ids[0], "split"),
        }
    }
    let selected = register_page(db, &of_category(FOOD), AmountAsc, 5, None)
        .await
        .unwrap();
    assert_eq!(selected.transactions.len(), 3);
    let cursor = register_page(db, &filter, AmountDesc, 1, None)
        .await
        .unwrap()
        .next
        .unwrap();
    for other in [AmountAsc, DateDesc, CategorizedDesc] {
        assert!(
            register_page(db, &filter, other, 1, Some(&cursor))
                .await
                .is_err()
        );
    }
}
