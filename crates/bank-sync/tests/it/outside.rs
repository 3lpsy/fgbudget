//! Payees a bridge words as transfers: kept so for the budget's own accounts, named plainly
//! for anybody else. Every bank, service, payee and amount is invented.

use std::collections::HashMap;
use std::sync::Arc;

use fgbudget_actual_queries::payees;
use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account};
use fgbudget_file_store::FileId;
use fgbudget_simplefin::Limits;
use fgbudget_writes::{Tz, now_of};
use serde_json::{Value, json};

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let (db, budgets) = (home.db.clone(), Arc::clone(&home.budgets));
    let http = reqwest::Client::new();
    let (limits, settings) = (Limits::default(), Settings::default());
    BankSync::new(db, budgets, http, limits, key, settings).unwrap()
}

/// A row whose payee and bank text differ, as a bridge reports them.
fn described(id: &str, day: &str, amount: &str, payee: &str, text: &str) -> Value {
    json!({
        "id": id, "posted": at(day).timestamp(), "amount": amount, "description": text,
        "payee": payee,
    })
}

/// Every payee's name by its id.
async fn payee_names(home: &Home) -> HashMap<String, String> {
    let now = now_of(Tz::UTC, at("2026-03-11")).unwrap();
    let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
    let budget = lease.budget(&home.file, now.millis).await.unwrap();
    let all = payees(budget.db()).await.unwrap();
    all.into_iter()
        .map(|payee| (payee.id, payee.name))
        .collect()
}

#[tokio::test]
async fn outside_money_through_a_payment_service_imports_as_a_plain_payee_both_ways() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    home.account("card", "Card", at("2026-03-01")).await;
    let connection = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let id = connection.unwrap().id;
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    let linked = sync.link_account(FILE, &id, link, at("2026-03-02"));
    linked.await.unwrap();
    let rows = vec![
        described(
            "T-1",
            "2026-03-05",
            "-120.00",
            "Transfer to Quillpay",
            "QUILLPAY *RIVER STONE",
        ),
        described(
            "T-2",
            "2026-03-06",
            "45.00",
            "Transfer from Quillpay",
            "QUILLPAY CASHOUT",
        ),
        described(
            "T-3",
            "2026-03-07",
            "-30.00",
            "Transfer to Card",
            "ONLINE TRANSFER TO CARD",
        ),
    ];
    let account = bank_account("ACT-1", "Everyday Checking", "1204.50", rows);
    bank.set_accounts(vec![account]);

    let summary = sync.sync_connection(&id, at("2026-03-10")).await.unwrap();
    assert_eq!(summary.added.len(), 3, "{summary:?}");
    let names = payee_names(&home).await;
    let rows = home.transactions().await;
    let read = |amount: i64| {
        let row = rows.iter().find(|row| row.amount == amount).unwrap();
        let payee = names[row.payee.as_ref().unwrap()].clone();
        let is_plain = row.category.is_none() && row.transfer_id.is_none();
        (payee, row.imported_payee.clone().unwrap(), is_plain)
    };
    // Money sent and money received are ordinary rows to categorize, under the one payee.
    let sent = (
        "Quillpay".to_owned(),
        "Transfer to Quillpay".to_owned(),
        true,
    );
    assert_eq!(read(-12_000), sent);
    let received = (
        "Quillpay".to_owned(),
        "Transfer from Quillpay".to_owned(),
        true,
    );
    assert_eq!(read(4_500), received);
    // The budget has an account called Card: that wording is its own and stays.
    assert_eq!(read(-3_000).0, "Transfer to Card");

    // The same rows again change nothing, however they are named now.
    let again = sync.sync_connection(&id, at("2026-03-11")).await.unwrap();
    assert_eq!(
        (again.added.len(), again.updated, again.unchanged),
        (0, 0, 3)
    );
}
