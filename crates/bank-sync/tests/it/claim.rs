//! A setup token is claimed once: the claim and the store end together whatever the caller
//! does, and the same token sent again finds what the first made. Every bank is invented.

use std::sync::Arc;
use std::time::Duration;

use fgbudget_bank_sync::{BankSync, BankSyncError, SealKey, Settings};
use fgbudget_bridge_fixtures::{FILE, FakeBank, Home, at};
use fgbudget_simplefin::Limits;

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let (http, budgets) = (reqwest::Client::new(), Arc::clone(&home.budgets));
    let (limits, settings) = (Limits::default(), Settings::default());
    BankSync::new(home.db.clone(), budgets, http, limits, key, settings).unwrap()
}

#[tokio::test]
async fn claim_the_same_token_sent_twice_answers_with_the_one_connection() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let first = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let again = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    assert_eq!(first.unwrap().id, again.unwrap().id);
    assert_eq!(bank.claims(), 1);
    assert_eq!(sync.connections(FILE).await.unwrap().len(), 1);
}

#[tokio::test]
async fn claim_a_request_dropped_after_the_claim_still_stores_the_connection() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    bank.stall_claims(Some(Duration::from_millis(300)));
    // The caller gives up while the bridge is still answering the claim.
    let token = bank.token();
    let asked = sync.connect(FILE, &token, at("2026-03-02"));
    let gone = tokio::time::timeout(Duration::from_millis(50), asked).await;
    assert!(gone.is_err(), "the request was not dropped");

    // The same token again waits for the first claim and is answered with its connection.
    bank.stall_claims(None);
    let retried = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let stored = sync.connections(FILE).await.unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(retried.unwrap().id, stored[0].id);
    assert_eq!(bank.claims(), 1);
}

#[tokio::test]
async fn claim_two_requests_at_once_with_one_token_claim_it_once() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    bank.stall_claims(Some(Duration::from_millis(100)));
    let token = bank.token();
    let (one, other) = tokio::join!(
        sync.connect(FILE, &token, at("2026-03-02")),
        sync.connect(FILE, &token, at("2026-03-02"))
    );
    assert_eq!(one.unwrap().id, other.unwrap().id);
    assert_eq!(bank.claims(), 1);
}

#[tokio::test]
async fn claim_a_reconnect_repeated_with_its_token_stands_and_the_first_token_is_refused() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let made_with = bank.token();
    let id = sync.connect(FILE, &made_with, at("2026-03-02")).await;
    let id = id.unwrap().id;

    bank.renew_token();
    let renewed = bank.token();
    let linked = sync.reconnect(FILE, &id, &renewed, at("2026-03-10")).await;
    let again = sync.reconnect(FILE, &id, &renewed, at("2026-03-10")).await;
    assert_eq!(linked.unwrap().id, again.unwrap().id);
    assert_eq!(bank.claims(), 1);

    // The token the connection was made with is spent, and the bridge is the one to say so.
    let spent = sync
        .reconnect(FILE, &id, &made_with, at("2026-03-11"))
        .await;
    assert!(matches!(spent, Err(BankSyncError::Refused(_))), "{spent:?}");
}
