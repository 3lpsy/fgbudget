//! A connection whose links were stored from version 1 answers, then read in version 2's
//! shape: the same accounts, no row imported twice, nothing settled twice. Every bank, payee
//! and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncState};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_transaction};
use fgbudget_simplefin::Limits;
use serde_json::{Value, json};

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let (http, budgets) = (reqwest::Client::new(), Arc::clone(&home.budgets));
    let (limits, settings) = (Limits::default(), Settings::default());
    BankSync::new(home.db.clone(), budgets, http, limits, key, settings).unwrap()
}

fn purchase(id: &str, day: &str, amount: &str, payee: &str) -> Value {
    bank_transaction(id, day, amount, payee)
}

/// The account as version 2 reports it: no `org`, a `conn_id` into `connections`.
fn account_v2(transactions: Vec<Value>) -> Value {
    json!({
        "id": "ACT-1",
        "name": "Everyday Checking",
        "conn_id": "CON-1",
        "currency": "USD",
        "balance": "1199.50",
        "balance-date": at("2026-03-11").timestamp(),
        "transactions": transactions,
    })
}

#[tokio::test]
async fn upgrade_links_stored_from_version_1_are_read_on_in_version_2() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let connection = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let id = connection.unwrap().id;
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &id, link, at("2026-03-02"))
        .await
        .unwrap();

    // Version 1: `org` names the bank and its domain.
    let first = purchase("T-1", "2026-03-05", "-12.34", "Pelican Grocery");
    let v1 = bank_account("ACT-1", "Everyday Checking", "1204.50", vec![first.clone()]);
    bank.set_accounts(vec![v1]);
    let before = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(before.state, SyncState::Working, "{before:?}");
    assert_eq!(before.added.len(), 1);
    let settled = home.starting_balances().await;
    let rows_before = home.transactions().await.len();

    // Version 2: the same account by the same id, through a connection, with a notice.
    let second = purchase("T-2", "2026-03-10", "-5.00", "Lantern Coffee");
    bank.set_accounts(vec![account_v2(vec![first, second])]);
    bank.set_connections(vec![json!({
        "conn_id": "CON-1",
        "name": "Harbor Credit Union - Robin",
        "org_id": "ORG-1",
        "sfin_url": "https://sfin.harbor.example.test",
    })]);
    bank.set_errors(vec![json!({
        "code": "act.missingdata",
        "msg": "Some transactions may be missing",
        "account_id": "ACT-1",
    })]);
    let after = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();

    // The notice is shown and the accounts it came with are still imported.
    assert_eq!(after.state, SyncState::Working, "{after:?}");
    assert_eq!(after.notices, ["Some transactions may be missing"]);
    // Only the new purchase is new: the first keeps its id in either shape.
    assert_eq!((after.added.len(), after.unchanged), (1, 1), "{after:?}");
    assert_eq!(home.transactions().await.len(), rows_before + 1);
    // Settled once, by the first sync.
    assert!(after.starting_balances.is_empty(), "{after:?}");
    assert_eq!(home.starting_balances().await, settled);

    // One connection, one link to the same account, and the bank it was first named after.
    let mut views = sync.connections(FILE).await.unwrap();
    assert_eq!(views.len(), 1);
    let view = views.remove(0);
    assert_eq!(view.account_ids, [ACCOUNT]);
    assert_eq!(view.links.len(), 1);
    let kept = view.links[0].institution.clone().unwrap();
    assert_eq!(kept.name, "Harbor Credit Union");
    assert_eq!(kept.domain.as_deref(), Some("harbor.example.test"));
    assert_eq!(view.institution, "Harbor Credit Union");
    assert_eq!(view.links[0].last_balance, Some(119_950));
}

#[tokio::test]
async fn upgrade_a_link_never_named_takes_the_connections_name_in_version_2() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let connection = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let id = connection.unwrap().id;
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &id, link, at("2026-03-02"))
        .await
        .unwrap();
    bank.set_accounts(vec![account_v2(Vec::new())]);
    // A connection with only its id and name is still read.
    bank.set_connections(vec![
        json!({"conn_id": "CON-1", "name": "Harbor Credit Union"}),
    ]);
    let summary = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{summary:?}");
    let view = sync.connections(FILE).await.unwrap().remove(0);
    let named = view.links[0].institution.clone().unwrap();
    assert_eq!(
        (named.name.as_str(), named.domain),
        ("Harbor Credit Union", None)
    );
}
