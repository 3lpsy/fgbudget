use super::StoredTransaction;
use super::put::put_transaction;

fn row() -> StoredTransaction {
    StoredTransaction {
        id: "t-1".to_owned(),
        account: Some("acct".to_owned()),
        date: Some(20_260_304),
        amount: -1250,
        ..StoredTransaction::default()
    }
}

#[test]
fn a_stored_row_survives_its_json() {
    let mut stored = row();
    stored.sort_order = Some(1_772_755_198_000.0);
    stored.notes = Some("coffee".to_owned());
    let text = serde_json::to_string(&stored).unwrap();
    assert_eq!(
        serde_json::from_str::<StoredTransaction>(&text).unwrap(),
        stored
    );
    // A field a later version adds reads as its default from an older record.
    let old: StoredTransaction = serde_json::from_str(r#"{"id":"t-1","amount":5}"#).unwrap();
    assert_eq!(
        (old.amount, old.tombstone, old.is_parent),
        (5, false, false)
    );
}

#[tokio::test]
async fn a_put_refuses_a_row_no_budget_could_hold() {
    let db = sea_orm::Database::connect("sqlite::memory:").await.unwrap();
    let mut early = row();
    early.date = Some(19_941_231);
    assert!(put_transaction(&db, &early).await.is_err());
    let mut huge = row();
    huge.amount = i64::MAX;
    assert!(put_transaction(&db, &huge).await.is_err());
    let mut blank = row();
    blank.id = String::new();
    assert!(put_transaction(&db, &blank).await.is_err());
}
