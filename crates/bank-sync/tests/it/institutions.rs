//! One connection reaching two institutions: each link keeps its own, and the connection is
//! named after all of them. Every bank, account and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{
    BankSync, ConnectionView, Institution, InstitutionCount, LinkInput, LinkView, SealKey,
    Settings, SyncState,
};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_account_at};
use fgbudget_changes::{NewAccount, create_account};
use fgbudget_file_store::FileId;
use fgbudget_orm::bank_connection;
use fgbudget_simplefin::Limits;
use fgbudget_writes::{Tz, apply_changes, now_of};
use sea_orm::{ActiveModelTrait, ActiveValue::Set, EntityTrait, IntoActiveModel};
use serde_json::Value;

const SAVINGS: &str = "savings";
const CARD: &str = "card";
const HARBOR: &str = "Harbor Credit Union";
const KESTREL: &str = "Kestrel Card";
const NEUTRAL: &str = "SimpleFIN connection";

fn service(home: &Home) -> Arc<BankSync> {
    BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        SealKey::from_hex(&"5a".repeat(32)).unwrap(),
        Settings::default(),
    )
    .unwrap()
}

async fn open(home: &Home, id: &str) {
    let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
    let account = NewAccount {
        id: id.to_owned(),
        name: id.to_uppercase(),
        offbudget: false,
        balance: 0,
    };
    let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
    let budget = lease.budget(&home.file, now.millis).await.unwrap();
    let changes = create_account(budget.db(), now, &account).await.unwrap();
    apply_changes(&mut lease, &home.file, &changes, now.millis)
        .await
        .unwrap();
}

/// Two accounts at the credit union and one at the card issuer, through one bridge.
fn two_banks() -> Vec<Value> {
    let kestrel = Some("kestrel.example.test");
    vec![
        bank_account("ACT-1", "Everyday Checking", "1204.50", Vec::new()),
        bank_account("ACT-2", "Rainy Day", "300.00", Vec::new()),
        bank_account_at(
            KESTREL,
            kestrel,
            "ACT-3",
            "Travel Card",
            "-45.10",
            Vec::new(),
        ),
    ]
}

/// A home with three open accounts and a connection, nothing linked or listed yet.
async fn connected(bank: &FakeBank) -> (Home, Arc<BankSync>, String) {
    let home = Home::new().await;
    open(&home, SAVINGS).await;
    open(&home, CARD).await;
    let sync = service(&home);
    let made = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let id = made.unwrap().id;
    bank.set_accounts(two_banks());
    (home, sync, id)
}

async fn link_all(sync: &Arc<BankSync>, connection: &str) {
    for (external, account) in [("ACT-1", ACCOUNT), ("ACT-2", SAVINGS), ("ACT-3", CARD)] {
        let input = LinkInput {
            external_id: external.to_owned(),
            external_name: external.to_owned(),
            account_id: account.to_owned(),
            sync_start: Some("2026-03-01".parse().unwrap()),
        };
        sync.link_account(FILE, connection, input, at("2026-03-02"))
            .await
            .unwrap();
    }
}

async fn view(sync: &Arc<BankSync>) -> ConnectionView {
    sync.connections(FILE).await.unwrap().remove(0)
}

fn counted(name: &str, domain: &str, account_count: u32) -> InstitutionCount {
    InstitutionCount {
        name: name.to_owned(),
        domain: Some(domain.to_owned()),
        account_count,
    }
}

fn both() -> [InstitutionCount; 2] {
    [
        counted(HARBOR, "harbor.example.test", 2),
        counted(KESTREL, "kestrel.example.test", 1),
    ]
}

/// Each link's institution name, by the bank's account id.
fn names<'a>(view: &'a ConnectionView) -> Vec<(&'a str, Option<&'a str>)> {
    let name = |link: &'a LinkView| link.institution.as_ref().map(|found| found.name.as_str());
    let mut names: Vec<_> = view
        .links
        .iter()
        .map(|link| (link.external_id.as_str(), name(link)))
        .collect();
    names.sort_unstable();
    names
}

#[tokio::test]
async fn institutions_of_two_orgs_are_kept_per_link_and_name_the_connection() {
    let bank = FakeBank::start().await;
    let (home, sync, id) = connected(&bank).await;
    link_all(&sync, &id).await;

    // Linked without the bank's list having been read: nothing is known yet.
    let before = view(&sync).await;
    assert_eq!(before.institution, NEUTRAL);
    assert!(before.institutions.is_empty(), "{before:?}");
    assert!(before.links.iter().all(|link| link.institution.is_none()));

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(summary.state, SyncState::Working, "{summary:?}");
    let after = view(&sync).await;
    assert_eq!(after.institutions, both());
    assert_eq!(after.institution, "Harbor Credit Union, Kestrel Card");
    assert_eq!(
        names(&after),
        [
            ("ACT-1", Some(HARBOR)),
            ("ACT-2", Some(HARBOR)),
            ("ACT-3", Some(KESTREL))
        ]
    );
    let card = after.links.iter().find(|link| link.external_id == "ACT-3");
    let domain = card.unwrap().institution.clone().unwrap().domain;
    assert_eq!(domain.as_deref(), Some("kestrel.example.test"));
    let row = bank_connection::Entity::find_by_id(id.as_str())
        .one(&home.db)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        row.institution.as_deref(),
        Some("Harbor Credit Union, Kestrel Card")
    );
}

#[tokio::test]
async fn institutions_backfill_replaces_a_name_taken_from_the_first_org() {
    let bank = FakeBank::start().await;
    let (home, sync, id) = connected(&bank).await;
    link_all(&sync, &id).await;
    // As a connection synced before links kept an institution: named after one bank.
    let row = bank_connection::Entity::find_by_id(id.as_str())
        .one(&home.db)
        .await
        .unwrap()
        .unwrap();
    let mut row = row.into_active_model();
    row.institution = Set(Some(HARBOR.to_owned()));
    row.update(&home.db).await.unwrap();
    let before = view(&sync).await;
    assert_eq!(before.institution, HARBOR);
    assert!(before.institutions.is_empty(), "{before:?}");

    sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    let after = view(&sync).await;
    assert_eq!(after.institution, "Harbor Credit Union, Kestrel Card");
    assert_eq!(after.institutions, both());

    // The bank renames itself: the next sync follows, and an account it leaves out keeps its own.
    bank.set_accounts(vec![bank_account_at(
        "Harbor Cooperative",
        None,
        "ACT-1",
        "Everyday Checking",
        "1204.50",
        Vec::new(),
    )]);
    sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(
        names(&view(&sync).await),
        [
            ("ACT-1", Some("Harbor Cooperative")),
            ("ACT-2", Some(HARBOR)),
            ("ACT-3", Some(KESTREL))
        ]
    );
    assert_eq!(
        view(&sync).await.institution,
        "Harbor Cooperative, Harbor Credit Union, Kestrel Card"
    );
}

#[tokio::test]
async fn institutions_offered_by_the_bank_are_kept_when_an_account_is_linked() {
    let bank = FakeBank::start().await;
    let (_home, sync, id) = connected(&bank).await;
    let listed = sync.provider_accounts(FILE, &id, at("2026-03-02")).await;
    let offered: Vec<Option<Institution>> = listed
        .unwrap()
        .into_iter()
        .map(|account| account.institution)
        .collect();
    let kestrel = Institution::new(Some(KESTREL), Some("kestrel.example.test"));
    assert_eq!(offered[2], kestrel);
    assert_eq!(offered[0].as_ref().unwrap().name, HARBOR);

    link_all(&sync, &id).await;
    let linked = view(&sync).await;
    assert_eq!(linked.institutions, both());
    assert_eq!(linked.institution, "Harbor Credit Union, Kestrel Card");
    assert_eq!(bank.queries().len(), 1, "linking asks the bridge nothing");
}
