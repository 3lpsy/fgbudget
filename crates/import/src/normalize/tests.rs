use std::collections::HashSet;

use fgbudget_rules::{Slot, World};
use serde_json::Value;

use super::title::title_case;
use super::{normalize_bank, normalize_file};
use crate::error::ImportError;
use crate::options::{BankOptions, PayeeNames};
use crate::rows::{BankRow, Incoming};

const VECTORS: &str = include_str!("../../../../tests/vectors/import.json");

fn world() -> World {
    let mut next = 0;
    let mut world = World::new(move || {
        next += 1;
        format!("minted-{next}")
    });
    world.add_payee("p-kwik", "Kwik Mart");
    world
}

#[test]
fn names_are_cased_as_upstream_cases_them() {
    let vectors: Value = serde_json::from_str(VECTORS).unwrap();
    let cases = vectors["machine"]["titles"].as_array().unwrap();
    assert_eq!(cases.len(), 90);
    for case in cases {
        let name = case["name"].as_str().unwrap();
        assert_eq!(
            title_case(name),
            case["title"].as_str().unwrap(),
            "{name:?}"
        );
    }
}

fn booked(name: &str) -> BankRow {
    BankRow {
        booked: true,
        amount: -1250,
        date: Some("2026-03-10".to_owned()),
        payee_name: Some(name.to_owned()),
        raw_synced_data: "{}".to_owned(),
        ..BankRow::default()
    }
}

#[test]
fn a_bank_row_keeps_its_name_as_given_and_doubles_the_hash_in_notes() {
    let row = BankRow {
        notes: Some("  ref #42 ".to_owned()),
        category: Some("gone".to_owned()),
        transaction_id: Some("t1".to_owned()),
        ..booked(" KWIK MART ")
    };
    let batch = normalize_bank(
        &[row],
        "acct",
        &BankOptions::default(),
        &HashSet::new(),
        &mut world(),
    )
    .unwrap();
    let row = &batch.rows[0];
    let t = &row.transaction;
    // The name is looked up untrimmed, so it is a new payee, and only the imported name is trimmed.
    assert_eq!(batch.pending_payees[0].name, " KWIK MART ");
    assert_eq!(t.payee, Slot::Value("minted-1".to_owned()));
    assert_eq!(t.imported_payee, Slot::Value("KWIK MART".to_owned()));
    assert_eq!(t.notes, Slot::Value("ref ##42".to_owned()));
    assert_eq!(t.category, Slot::Null);
    assert_eq!(t.cleared, Slot::Value(true));
    assert_eq!(row.imported_id.as_deref(), Some("t1"));
    assert_eq!(row.raw_synced_data.as_deref(), Some("{}"));
}

#[test]
fn a_bank_row_without_an_id_borrows_the_internal_one_only_when_booked() {
    let internal = |booked_flag: bool| BankRow {
        booked: booked_flag,
        internal_transaction_id: Some("i7".to_owned()),
        provider_account: Some("bank-acct".to_owned()),
        ..booked("Kwik Mart")
    };
    let options = BankOptions {
        import_notes: false,
        ..BankOptions::default()
    };
    let rows = [internal(true), internal(false)];
    let batch = normalize_bank(&rows, "acct", &options, &HashSet::new(), &mut world()).unwrap();
    assert_eq!(batch.rows[0].imported_id.as_deref(), Some("bank-acct-i7"));
    assert_eq!(batch.rows[1].imported_id, None);
    assert_eq!(
        batch.rows[0].transaction.payee,
        Slot::Value("p-kwik".to_owned())
    );
    assert!(batch.pending_payees.is_empty());
}

#[test]
fn pending_rows_are_left_out_when_the_account_says_so_and_keep_their_position() {
    let pending = BankRow {
        booked: false,
        ..booked("Kwik Mart")
    };
    let options = BankOptions {
        import_pending: false,
        ..BankOptions::default()
    };
    let rows = [pending, booked("Kwik Mart")];
    let batch = normalize_bank(&rows, "acct", &options, &HashSet::new(), &mut world()).unwrap();
    assert_eq!(batch.rows.len(), 1);
    assert_eq!(batch.rows[0].source, 1);
}

#[test]
fn a_bank_row_needs_a_date_and_a_name_and_an_empty_name_is_no_payee() {
    let run = |row: BankRow| {
        normalize_bank(
            &[row],
            "acct",
            &BankOptions::default(),
            &HashSet::new(),
            &mut world(),
        )
    };
    assert_eq!(
        run(BankRow {
            date: None,
            ..booked("x")
        }),
        Err(ImportError::DateRequired { row: 0 })
    );
    assert_eq!(
        run(BankRow {
            payee_name: None,
            ..booked("x")
        }),
        Err(ImportError::PayeeNameRequired { row: 0 })
    );
    let batch = run(booked("")).unwrap();
    assert!(batch.rows[0].transaction.payee.is_absent());
    assert_eq!(
        batch.rows[0].transaction.imported_payee,
        Slot::Value(String::new())
    );
}

#[test]
fn a_file_row_takes_its_imported_payee_from_the_cased_name() {
    let rows: Vec<Incoming> = serde_json::from_value(serde_json::json!([
        {"date": "2026-03-10", "payee_name": " kwik MART\u{feff}"},
        {"date": "2026-03-10", "payee_name": "kwik mart", "imported_payee": " KWIK 0042 ", "payee": "p-other"},
        {"date": "2026-03-10", "payee_name": ""}
    ]))
    .unwrap();
    let batch = normalize_file(&rows, "acct", PayeeNames::TitleCase, &mut world()).unwrap();
    let t = |index: usize| &batch.rows[index].transaction;
    assert_eq!(t(0).payee, Slot::Value("p-kwik".to_owned()));
    assert_eq!(t(0).imported_payee, Slot::Value("Kwik Mart".to_owned()));
    assert!(t(0).payee_name.is_absent());
    assert_eq!(t(1).payee, Slot::Value("p-other".to_owned()));
    assert_eq!(t(1).imported_payee, Slot::Value("KWIK 0042".to_owned()));
    // An empty name is kept as the imported payee, as upstream's `||` leaves it.
    assert_eq!(t(2).imported_payee, Slot::Value(String::new()));
    assert!(t(2).payee.is_absent());
    assert_eq!(t(2).category, Slot::Null);
    assert_eq!(t(2).account, Slot::Value("acct".to_owned()));
}
