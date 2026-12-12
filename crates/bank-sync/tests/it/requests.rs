//! The daily request budget against a fake bridge on loopback: every read of the bridge is
//! counted per connection over a rolling day, in the database. Every bank is invented.

use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, TimeDelta, Utc};
use fgbudget_bank_sync::{BankSync, BankSyncError, LinkInput, SealKey, Settings, SyncState};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account};
use fgbudget_simplefin::Limits;

/// A service that splits a sync into windows of `range_days` and allows `daily` requests.
fn service(home: &Home, range_days: u32, daily: u32) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let limits = Limits {
        max_range_days: range_days,
        max_windows: 3,
        ..Limits::default()
    };
    let settings = Settings {
        max_daily_requests: daily,
        ..Settings::default()
    };
    let http = reqwest::Client::new();
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        http,
        limits,
        key,
        settings,
    )
    .unwrap()
}

/// Noon of the tenth of March plus some minutes.
fn after(minutes: i64) -> DateTime<Utc> {
    at("2026-03-10") + TimeDelta::minutes(minutes)
}

/// Connects the bank, which offers one account, and links it from the first of March.
async fn linked(bank: &FakeBank, sync: &Arc<BankSync>) -> String {
    let connection = sync.connect(FILE, &bank.token(), after(0)).await.unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &connection.id, link, after(0))
        .await
        .unwrap();
    let account = bank_account("ACT-1", "Everyday Checking", "1204.50", Vec::new());
    bank.set_accounts(vec![account]);
    connection.id
}

async fn used(sync: &Arc<BankSync>, id: &str, now: DateTime<Utc>) -> u32 {
    sync.request_usage(id, now).await.unwrap().count
}

fn retry_of<T: std::fmt::Debug>(answer: Result<T, BankSyncError>) -> DateTime<Utc> {
    match answer {
        Err(BankSyncError::RequestLimit { retry_at }) => retry_at,
        other => panic!("the request limit did not refuse: {other:?}"),
    }
}

#[tokio::test]
async fn budget_the_request_past_the_ceiling_waits_until_the_oldest_leaves_the_day() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    // Four a day: the claim that linked the bank, then three listings.
    let sync = service(&home, 90, 4);
    let id = linked(&bank, &sync).await;
    for hour in 0..3 {
        let listed = sync.provider_accounts(FILE, &id, after(hour * 60)).await;
        assert_eq!(listed.unwrap().len(), 1);
    }
    assert_eq!(bank.queries().len(), 3);

    let fourth = sync.provider_accounts(FILE, &id, after(180)).await;
    assert_eq!(retry_of(fourth), after(24 * 60));
    let late = sync.provider_accounts(FILE, &id, after(24 * 60 - 1)).await;
    assert_eq!(retry_of(late), after(24 * 60));
    assert_eq!(bank.queries().len(), 3, "a refused request was sent");

    // The claim and the first listing are a day old: two fit, and the next waits for the
    // second listing to leave.
    for minutes in [24 * 60, 24 * 60 + 6] {
        let moved = sync.provider_accounts(FILE, &id, after(minutes)).await;
        assert_eq!(moved.unwrap().len(), 1);
    }
    assert_eq!(bank.queries().len(), 5);
    let again = sync.provider_accounts(FILE, &id, after(24 * 60 + 20)).await;
    assert_eq!(retry_of(again), after(25 * 60));
    let usage = sync.request_usage(&id, after(24 * 60 + 20)).await.unwrap();
    assert_eq!((usage.count, usage.limit), (4, 4));
    assert_eq!(usage.last_at, Some(after(24 * 60 + 6)));
    // The oldest request leaves when the refused one would fit: the two agree.
    assert_eq!(usage.frees_at, Some(after(25 * 60)));
}

#[tokio::test]
async fn budget_the_count_survives_a_restart_of_the_service() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let first = service(&home, 90, 4);
    let id = linked(&bank, &first).await;
    for hour in 0..3 {
        let listed = first.provider_accounts(FILE, &id, after(hour * 60)).await;
        listed.unwrap();
    }
    drop(first);

    // A new service over the same database remembers nothing but what is stored.
    let restarted = service(&home, 90, 4);
    assert_eq!(used(&restarted, &id, after(200)).await, 4);
    let refused = restarted.provider_accounts(FILE, &id, after(200)).await;
    assert_eq!(retry_of(refused), after(24 * 60));
    let sync = restarted.sync_connection(&id, after(200)).await;
    assert_eq!(retry_of(sync), after(24 * 60));
    assert_eq!(bank.queries().len(), 3);
}

#[tokio::test]
async fn budget_the_claim_a_sync_a_listing_and_seeding_are_each_counted() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    assert_eq!(
        used(&sync, &id, after(0)).await,
        1,
        "the claim was not counted"
    );

    let summary = sync.sync_connection(&id, after(0)).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{:?}", summary.message);
    assert_eq!(
        (used(&sync, &id, after(0)).await, bank.queries().len()),
        (2, 1)
    );

    sync.provider_accounts(FILE, &id, after(10)).await.unwrap();
    assert_eq!(
        (used(&sync, &id, after(10)).await, bank.queries().len()),
        (3, 2)
    );

    // The budget account is linked to ACT-1 already, so this pair must ask what is offered.
    let pairs = [("Rainy Day".to_owned(), "Checking".to_owned())];
    let seeded = sync.seed_links(FILE, &pairs, after(20)).await.unwrap();
    assert_eq!((seeded.linked, seeded.waiting), (0, 1), "{seeded:?}");
    assert_eq!(seeded.limited_until, None);
    assert_eq!(
        (used(&sync, &id, after(20)).await, bank.queries().len()),
        (4, 3)
    );

    // A bridge that fails was still asked.
    bank.fail(Some(500));
    let failed = sync.sync_connection(&id, after(30)).await.unwrap();
    assert_eq!(failed.state, SyncState::Failed);
    assert_eq!(
        (used(&sync, &id, after(30)).await, bank.queries().len()),
        (5, 4)
    );
}

#[tokio::test]
async fn budget_a_reconnect_past_the_ceiling_is_refused_and_its_token_stays_unspent() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    // Three a day: the claim that linked the bank and two listings.
    let sync = service(&home, 90, 3);
    let id = linked(&bank, &sync).await;
    for hour in 0..2 {
        let listed = sync.provider_accounts(FILE, &id, after(hour * 60)).await;
        listed.unwrap();
    }
    assert_eq!(used(&sync, &id, after(120)).await, 3);

    // A person made a new token; the bridge would accept exactly one claim of it.
    bank.renew_token();
    let refused = sync.reconnect(FILE, &id, &bank.token(), after(120)).await;
    assert_eq!(retry_of(refused), after(24 * 60));
    assert_eq!(
        used(&sync, &id, after(120)).await,
        3,
        "a refused claim was counted"
    );

    // A day on the same token still works: the refused attempt never reached the bridge.
    let linked = sync
        .reconnect(FILE, &id, &bank.token(), after(24 * 60))
        .await;
    assert_eq!(linked.unwrap().id, id);
    assert_eq!(used(&sync, &id, after(24 * 60)).await, 2);
}

#[tokio::test]
async fn budget_a_sync_split_into_windows_counts_every_request_it_sends() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    // Eleven days from the first of March to the twelfth, five days a request: three, on
    // top of the claim that linked the bank.
    let sync = service(&home, 5, 5);
    let id = linked(&bank, &sync).await;
    assert_eq!(sync.sync_wait(&id, after(0)).await.unwrap(), None);
    let summary = sync.sync_connection(&id, after(0)).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{:?}", summary.message);
    assert_eq!(
        (used(&sync, &id, after(0)).await, bank.queries().len()),
        (4, 3)
    );

    // The next sync starts five days back: two requests, and only one is left today.
    assert_eq!(
        sync.sync_wait(&id, after(60)).await.unwrap(),
        Some(after(24 * 60))
    );
    let refused = sync.sync_connection(&id, after(60)).await;
    assert_eq!(retry_of(refused), after(24 * 60));
    assert_eq!(bank.queries().len(), 3, "part of a refused sync was sent");
    let view = sync.connections(FILE).await.unwrap().remove(0);
    assert_eq!(view.last_sync_at, Some(after(0)));
    assert_eq!(view.message, None);

    // One request still fits, and it is the account list's to take.
    sync.provider_accounts(FILE, &id, after(60)).await.unwrap();
    assert_eq!(used(&sync, &id, after(60)).await, 5);
}

#[tokio::test]
async fn budget_two_account_listings_inside_five_minutes_ask_the_bridge_once() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    let first = sync.provider_accounts(FILE, &id, after(0)).await.unwrap();
    let second = sync.provider_accounts(FILE, &id, after(4)).await.unwrap();
    assert_eq!(first, second);
    assert_eq!(
        (used(&sync, &id, after(4)).await, bank.queries().len()),
        (2, 1)
    );

    // Seeding reads the same list.
    let pairs = [("Rainy Day".to_owned(), "Checking".to_owned())];
    sync.seed_links(FILE, &pairs, after(4)).await.unwrap();
    assert_eq!(bank.queries().len(), 1);

    sync.provider_accounts(FILE, &id, after(6)).await.unwrap();
    assert_eq!(bank.queries().len(), 2);

    // A connection linked again may offer other accounts: its list is asked for anew.
    bank.renew_token();
    sync.reconnect(FILE, &id, &bank.token(), after(7))
        .await
        .unwrap();
    sync.provider_accounts(FILE, &id, after(7)).await.unwrap();
    // Two claims and three listings.
    assert_eq!(
        (used(&sync, &id, after(7)).await, bank.queries().len()),
        (5, 3)
    );
}

#[tokio::test]
async fn budget_seeding_stops_at_half_the_day_and_leaves_its_pairs_waiting() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    // Six a day, three of them seeding's: the claim and two listings use those up.
    let sync = service(&home, 90, 6);
    let id = linked(&bank, &sync).await;
    sync.provider_accounts(FILE, &id, after(0)).await.unwrap();
    sync.provider_accounts(FILE, &id, after(60)).await.unwrap();

    let pairs = [("Rainy Day".to_owned(), "Checking".to_owned())];
    let seeded = sync.seed_links(FILE, &pairs, after(120)).await.unwrap();
    assert_eq!((seeded.linked, seeded.kept, seeded.waiting), (0, 0, 1));
    assert_eq!(seeded.limited_until, Some(after(24 * 60)));
    assert_eq!(bank.queries().len(), 2, "seeding asked past its half");

    // The other half is still there for a sync and for the linking screen.
    sync.provider_accounts(FILE, &id, after(120)).await.unwrap();
    let summary = sync.sync_connection(&id, after(120)).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{:?}", summary.message);
    assert_eq!(
        (used(&sync, &id, after(120)).await, bank.queries().len()),
        (5, 4)
    );
}

#[tokio::test]
async fn budget_the_linking_list_gives_up_on_a_silent_bridge_long_before_a_sync_would() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let settings = Settings {
        accounts_timeout: Duration::from_secs(1),
        ..Settings::default()
    };
    let sync = BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        key,
        settings,
    )
    .unwrap();
    let id = linked(&bank, &sync).await;
    // The bridge takes far longer than the list is given, and far less than a sync is.
    bank.stall(Some(Duration::from_secs(8)));
    let asked = Instant::now();
    let silent = sync.provider_accounts(FILE, &id, after(10)).await;
    assert!(
        matches!(silent, Err(BankSyncError::Unreachable(_))),
        "{silent:?}"
    );
    assert!(asked.elapsed() < Duration::from_secs(6), "the list waited");
    // Nothing was remembered of the silence: the bridge is asked again and answers.
    bank.stall(None);
    let listed = sync.provider_accounts(FILE, &id, after(11)).await.unwrap();
    assert_eq!(listed.len(), 1);
}

#[tokio::test]
async fn budget_a_ceiling_one_sync_could_not_fit_under_is_refused_at_construction() {
    let home = Home::new().await;
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let settings = Settings {
        max_daily_requests: 7,
        ..Settings::default()
    };
    // The default client may split one sync into eight requests.
    let built = BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        key,
        settings,
    );
    assert!(matches!(built, Err(BankSyncError::Invalid(_))));
}

#[tokio::test]
async fn budget_a_followed_redirect_counts_as_one_more_request() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    // As the server builds it: the client itself follows nothing.
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let (limits, settings) = (Limits::default(), Settings::default());
    let budgets = Arc::clone(&home.budgets);
    let sync = BankSync::new(home.db.clone(), budgets, http, limits, key, settings).unwrap();
    let id = linked(&bank, &sync).await;
    assert_eq!(used(&sync, &id, after(0)).await, 1);

    bank.move_accounts(true);
    let offered = sync.provider_accounts(FILE, &id, after(1)).await.unwrap();
    assert_eq!(offered.len(), 1);
    // The claim, the listing and the hop the bridge sent it on.
    assert_eq!(used(&sync, &id, after(1)).await, 3);
    assert_eq!(bank.queries().len(), 1);
}

#[tokio::test]
async fn budget_a_misuse_notice_is_kept_from_the_person_and_other_notices_are_shown() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home, 90, 20);
    let id = linked(&bank, &sync).await;
    bank.set_errors(vec![
        serde_json::json!({"code": "gen.api", "msg": "Unknown parameter"}),
        serde_json::json!({"code": "act.failed", "msg": "Harbor did not answer\u{7}", "account_id": "ACT-1"}),
    ]);
    let summary = sync.sync_connection(&id, after(1)).await.unwrap();
    assert_eq!(summary.notices, ["Harbor did not answer"]);
    // The log line keeps every code, the misuse's too, and none of the bank's words.
    assert_eq!(summary.upstream_codes, ["gen.api", "act.failed"]);
    // Each account's share of the sync is kept for the log, by id and counts.
    let shares = summary.accounts.iter();
    let shares: Vec<_> = shares
        .map(|a| (a.account_id.as_str(), a.is_imported))
        .collect();
    assert_eq!(shares, [(ACCOUNT, true)]);
    assert_eq!(summary.state, SyncState::Working);
}
