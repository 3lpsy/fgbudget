use std::collections::HashSet;

use fgbudget_import::Existing;

use fgbudget_simplefin::{Account, Connection};
use serde_json::{Value, json};

use crate::institution::{InstitutionCount, label, of_account};
use crate::sync::closest_for_tests as closest;
use crate::{SealError, SealKey, Settings};

/// An account as the bridge reports it, of an `org` or through a version 2 connection.
fn reported(org: Value, conn_id: Option<&str>) -> Account {
    let account = json!({
        "org": org, "conn_id": conn_id, "id": "ACT-1", "name": "Everyday Checking",
        "currency": "USD", "balance": "12.00", "balance-date": 1_772_720_527,
    });
    serde_json::from_value(account).unwrap()
}

#[test]
fn institution_of_an_account_is_its_org_then_its_connection_then_none() {
    let through = Connection {
        conn_id: "CON-1".to_owned(),
        name: "Kestrel Card".to_owned(),
        org_id: "ORG-1".to_owned(),
        org_url: None,
        sfin_url: "https://bridge.example.test/simplefin".to_owned(),
    };
    let connections = [through];
    let named = json!({"name": " Harbor Credit\u{7} Union ", "domain": "harbor.example.test"});
    let found = of_account(&reported(named, None), &connections).unwrap();
    assert_eq!(
        (found.name.as_str(), found.domain.as_deref()),
        ("Harbor Credit Union", Some("harbor.example.test"))
    );
    let only_domain = json!({"domain": "harbor.example.test"});
    let found = of_account(&reported(only_domain, None), &connections).unwrap();
    assert_eq!(found.name, "harbor.example.test");
    let found = of_account(
        &reported(json!({"name": "  "}), Some("CON-1")),
        &connections,
    )
    .unwrap();
    assert_eq!((found.name.as_str(), found.domain), ("Kestrel Card", None));
    assert_eq!(
        of_account(&reported(Value::Null, Some("CON-9")), &connections),
        None
    );
    assert_eq!(of_account(&reported(Value::Null, None), &[]), None);
}

#[test]
fn institution_label_lists_each_name_once_and_is_none_without_any() {
    let counted = |name: &str, domain: Option<&str>| InstitutionCount {
        name: name.to_owned(),
        domain: domain.map(str::to_owned),
        account_count: 1,
    };
    let institutions = [
        counted("Harbor Credit Union", None),
        counted("Harbor Credit Union", Some("harbor.example.test")),
        counted("Kestrel Card", None),
    ];
    assert_eq!(
        label(&institutions).as_deref(),
        Some("Harbor Credit Union, Kestrel Card")
    );
    assert_eq!(label(&[]), None);
}

fn key(byte: &str) -> SealKey {
    SealKey::from_hex(&byte.repeat(32)).unwrap()
}

#[test]
fn a_sealed_url_opens_only_with_its_key_and_its_row() {
    let sealed = key("ab")
        .seal("connection-1", "https://user:pass@bridge.example/simplefin")
        .unwrap();
    assert!(sealed.starts_with("v1:"));
    assert!(!sealed.contains("pass"));
    assert_eq!(
        key("ab").open("connection-1", &sealed).unwrap(),
        "https://user:pass@bridge.example/simplefin"
    );
    assert_eq!(
        key("cd").open("connection-1", &sealed),
        Err(SealError::Open)
    );
    assert_eq!(
        key("ab").open("connection-2", &sealed),
        Err(SealError::Open)
    );
    assert_eq!(
        key("ab").open("connection-1", "v1:AAAA"),
        Err(SealError::Open)
    );
}

#[test]
fn sealing_twice_gives_different_text() {
    let key = key("01");
    assert_ne!(
        key.seal("c", "secret").unwrap(),
        key.seal("c", "secret").unwrap()
    );
}

#[test]
fn a_key_is_64_hex_characters_and_never_printed() {
    assert_eq!(SealKey::from_hex("abcd").unwrap_err(), SealError::Key);
    assert_eq!(
        SealKey::from_hex(&"zz".repeat(32)).unwrap_err(),
        SealError::Key
    );
    assert_eq!(format!("{:?}", key("ab")), "SealKey(..)");
}

fn entered(id: &str, amount: i64, date: &str) -> Existing {
    Existing {
        id: id.to_owned(),
        amount,
        date: date.to_owned(),
        ..Existing::default()
    }
}

#[test]
fn a_near_miss_is_the_closest_unimported_row_within_the_tolerance() {
    let settings = Settings::default();
    let mut imported = entered("imported", -4000, "2026-03-02");
    imported.imported_id = Some("bank-9".to_owned());
    imported.raw_synced_data = Some("{}".to_owned());
    let rows = [
        entered("far", -9000, "2026-03-02"),
        entered("close", -4500, "2026-03-04"),
        entered("closer", -4100, "2026-03-09"),
        entered("income", 4000, "2026-03-02"),
        entered("old", -4000, "2026-01-02"),
        imported,
    ];
    let none = HashSet::new();
    let found = closest(-4000, "2026-03-02", &rows, &none, &settings).unwrap();
    assert_eq!(found.id, "closer");
    let taken = HashSet::from(["closer".to_owned()]);
    let found = closest(-4000, "2026-03-02", &rows, &taken, &settings).unwrap();
    assert_eq!(found.id, "close");
    let off = Settings {
        duplicate_percent: 0,
        ..Settings::default()
    };
    assert!(closest(-4000, "2026-03-02", &rows, &none, &off).is_none());
}

#[test]
fn a_near_miss_is_another_sources_import_only_at_the_very_amount() {
    let settings = Settings::default();
    // A row a bank's file brought in another client: an id, and none of a sync's data.
    let mut filed = entered("filed", -4000, "2026-03-03");
    filed.imported_id = Some("FITID-77".to_owned());
    let mut near = entered("filed-near", -4100, "2026-03-02");
    near.imported_id = Some("FITID-78".to_owned());
    let rows = [near, filed];
    let none = HashSet::new();
    let found = closest(-4000, "2026-03-02", &rows, &none, &settings).unwrap();
    assert_eq!(found.id, "filed");
    let taken = HashSet::from(["filed".to_owned()]);
    assert!(closest(-4000, "2026-03-02", &rows, &taken, &settings).is_none());
}

#[test]
fn settings_the_accounts_timeout_is_one_second_to_a_minute() {
    let within = |secs| Settings {
        accounts_timeout: std::time::Duration::from_secs(secs),
        ..Settings::default()
    };
    assert_eq!(Settings::default().accounts_timeout.as_secs(), 15);
    assert!(within(1).ensure_valid().is_ok() && within(60).ensure_valid().is_ok());
    assert!(within(0).ensure_valid().is_err() && within(61).ensure_valid().is_err());
}
