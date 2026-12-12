//! Bank sync's "today" at a moment that is one day in UTC and another in the server's zone.
//! Every bank and account is invented.

use std::sync::Arc;

use chrono::{DateTime, TimeZone, Utc};
use fgbudget_bank_sync::{BankSync, BankSyncError, LinkInput, SealKey, Settings, SyncState};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, bank_account};
use fgbudget_simplefin::Limits;
use fgbudget_writes::Tz;

/// March 1, 2026 and the two days after it, as the bridge counts days: UTC midnights.
const MARCH_1: i64 = 1_772_323_200;
const DAY: i64 = 86_400;

fn service(home: &Home, timezone: Tz) -> Arc<BankSync> {
    let settings = Settings {
        timezone,
        ..Settings::default()
    };
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        SealKey::from_hex(&"5a".repeat(32)).unwrap(),
        settings,
    )
    .unwrap()
}

fn link(start: &str) -> LinkInput {
    LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some(start.parse().unwrap()),
    }
}

/// 05:30 UTC on March 2: 23:30 on March 1 in Chicago.
fn late() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 2, 5, 30, 0).unwrap()
}

/// Links from March 1, syncs at `late` and returns the query the bridge was asked with.
async fn synced_query(timezone: Tz) -> String {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, timezone);
    let connection = sync.connect(FILE, &bank.token(), late()).await.unwrap();
    sync.link_account(FILE, &connection.id, link("2026-03-01"), late())
        .await
        .unwrap();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "10.00",
        Vec::new(),
    )]);
    let summary = sync.sync_connection(&connection.id, late()).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{:?}", summary.message);
    bank.queries().pop().unwrap()
}

#[tokio::test]
async fn zone_bank_sync_window_ends_two_days_after_the_zones_today() {
    let chicago = synced_query(Tz::America__Chicago).await;
    assert!(
        chicago.contains(&format!("start-date={MARCH_1}")),
        "{chicago}"
    );
    assert!(
        chicago.contains(&format!("end-date={}", MARCH_1 + 2 * DAY)),
        "{chicago}"
    );
    // The same moment on a UTC server is already March 2.
    let utc = synced_query(Tz::UTC).await;
    assert!(utc.contains(&format!("start-date={MARCH_1}")), "{utc}");
    assert!(
        utc.contains(&format!("end-date={}", MARCH_1 + 3 * DAY)),
        "{utc}"
    );
}

#[tokio::test]
async fn zone_bank_link_refuses_a_start_that_is_tomorrow_in_the_zone() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let chicago = service(&home, Tz::America__Chicago);
    let connection = chicago.connect(FILE, &bank.token(), late()).await.unwrap();
    // March 2 has begun in UTC and not yet in Chicago.
    let refused = chicago
        .link_account(FILE, &connection.id, link("2026-03-02"), late())
        .await;
    assert!(
        matches!(refused, Err(BankSyncError::Invalid(_))),
        "{refused:?}"
    );
    let utc = service(&home, Tz::UTC);
    utc.link_account(FILE, &connection.id, link("2026-03-02"), late())
        .await
        .unwrap();
}
