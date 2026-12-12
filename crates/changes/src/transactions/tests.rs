use super::new::{ensure_date, ensure_parts_add_up};
use super::{NewPart, NewTransaction};

fn transaction(amount: i64, parts: &[i64]) -> NewTransaction {
    let part = |(index, amount): (usize, &i64)| NewPart {
        id: format!("part-{index}"),
        amount: *amount,
        payee: None,
        category: None,
        notes: None,
    };
    NewTransaction {
        schedule: None,
        id: "t".to_owned(),
        account: "a".to_owned(),
        date: "2026-03-04".parse().unwrap(),
        amount,
        payee: None,
        category: None,
        notes: None,
        cleared: true,
        imported_id: None,
        imported_payee: None,
        parts: parts.iter().enumerate().map(part).collect(),
    }
}

#[test]
fn parts_must_add_up_exactly() {
    assert!(ensure_parts_add_up(-3000, &[-1000, -2000]).is_ok());
    assert!(ensure_parts_add_up(-3000, &[-1000, -1999]).is_err());
    assert!(ensure_parts_add_up(0, &[i64::MAX, 1]).is_err());
    assert!(transaction(-3000, &[-1000, -2000]).validate().is_ok());
    assert!(transaction(-3000, &[-1000, -2001]).validate().is_err());
}

#[test]
fn a_transaction_out_of_range_is_refused() {
    assert!(transaction(1 << 52, &[]).validate().is_err());
    assert!(transaction(i64::MIN, &[]).validate().is_err());
    let mut early = transaction(5, &[]);
    early.date = "1994-12-31".parse().unwrap();
    assert!(early.validate().is_err());
    assert!(ensure_date("1995-01-01".parse().unwrap()).is_ok());
    let mut same = transaction(-3000, &[-3000]);
    same.parts[0].id = "t".to_owned();
    assert!(same.validate().is_err());
    let mut blank = transaction(5, &[]);
    blank.account = String::new();
    assert!(blank.validate().is_err());
}

#[test]
fn imported_columns_are_written_only_when_given() {
    use super::{Imported, set_imported};
    assert!(set_imported("t", &Imported::default()).unwrap().is_empty());
    let bank = Imported {
        imported_id: Some("bank-1".to_owned()),
        imported_payee: None,
        raw_synced_data: Some("{}".to_owned()),
    };
    let changes = set_imported("t", &bank).unwrap();
    let [fgbudget_sync_core::Change::Update { table, columns, .. }] = changes.as_slice() else {
        panic!("one update expected: {changes:?}");
    };
    assert_eq!(table, "transactions");
    let names: Vec<&str> = columns.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["financial_id", "raw_synced_data"]);
    let blank = Imported {
        imported_id: Some(String::new()),
        ..Imported::default()
    };
    assert!(set_imported("t", &blank).is_err());
}
