//! Bank sync and transfers: a payment between two accounts that two banks each report is
//! linked as one transfer, asked about when it is not certain, and never paired again after
//! a split-apart. Every bank, payee and amount is invented.

use std::sync::Arc;

use fgbudget_actual_queries::{Transaction, payees};
use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings, SyncSummary};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_account_at, bank_transaction,
};
use fgbudget_changes::{RuleRow, create_rule, new_id};
use fgbudget_file_store::FileId;
use fgbudget_merge::{DistinctPairs, Kind, split_apart, summaries};
use fgbudget_simplefin::Limits;
use fgbudget_writes::{Tz, now_of};
use serde_json::{Value, json};

const CARD: &str = "card";

fn service(home: &Home) -> Arc<BankSync> {
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let (db, budgets) = (home.db.clone(), Arc::clone(&home.budgets));
    let http = reqwest::Client::new();
    let (limits, settings) = (Limits::default(), Settings::default());
    BankSync::new(db, budgets, http, limits, key, settings).unwrap()
}

/// What the bank reports: its checking account and its card, each with these rows.
fn reported(checking: Vec<Value>, card: Vec<Value>) -> Vec<Value> {
    vec![
        bank_account("ACT-1", "Everyday Checking", "1204.50", checking),
        bank_account("ACT-2", "Harbor Card", "-420.00", card),
    ]
}

fn paid_out() -> Value {
    bank_transaction("T-1", "2026-03-05", "-420.00", "Harbor Card Autopay")
}

fn paid_in() -> Value {
    bank_transaction("C-1", "2026-03-06", "420.00", "Payment Thank You")
}

/// A home with a card account beside checking, and a connection whose bank accounts are
/// linked to budget accounts in the order given, from the first of March.
async fn linked(
    home: &Home,
    bank: &FakeBank,
    sync: &Arc<BankSync>,
    links: &[(&str, &str)],
) -> String {
    home.account(CARD, "Card", at("2026-03-01")).await;
    let connection = sync.connect(FILE, &bank.token(), at("2026-03-02")).await;
    let connection = connection.unwrap();
    for (index, (external, account)) in links.iter().enumerate() {
        let link = LinkInput {
            external_id: (*external).to_owned(),
            external_name: format!("Account {external}"),
            account_id: (*account).to_owned(),
            sync_start: Some("2026-03-01".parse().unwrap()),
        };
        let when = at("2026-03-02") + chrono::Duration::minutes(index as i64);
        let made = sync.link_account(FILE, &connection.id, link, when);
        made.await.unwrap();
    }
    connection.id
}

const BOTH: [(&str, &str); 2] = [("ACT-1", ACCOUNT), ("ACT-2", CARD)];

async fn row_in(home: &Home, account: &str) -> Vec<Transaction> {
    let rows = home.transactions().await;
    let of_account = |row: &Transaction| row.account.as_deref() == Some(account);
    rows.into_iter().filter(of_account).collect()
}

/// The checking half and the card half when the budget holds exactly one transfer.
async fn one_transfer(home: &Home) -> (Transaction, Transaction) {
    let (out, back) = (row_in(home, ACCOUNT).await, row_in(home, CARD).await);
    assert_eq!((out.len(), back.len()), (1, 1), "{out:?} {back:?}");
    let (out, back) = (out[0].clone(), back[0].clone());
    assert_eq!(out.transfer_id.as_deref(), Some(back.id.as_str()));
    assert_eq!(back.transfer_id.as_deref(), Some(out.id.as_str()));
    assert_eq!(out.transfer_account.as_deref(), Some(CARD));
    assert_eq!(back.transfer_account.as_deref(), Some(ACCOUNT));
    (out, back)
}

async fn synced(sync: &Arc<BankSync>, id: &str, day: &str) -> SyncSummary {
    sync.sync_connection(id, at(day)).await.unwrap()
}

#[tokio::test]
async fn transfer_twins_of_two_bank_accounts_are_linked_and_stay_apart_after_split_apart() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    bank.set_accounts(reported(vec![paid_out()], vec![paid_in()]));
    let first = synced(&sync, &id, "2026-03-10").await;
    assert_eq!((first.added.len(), first.transfers), (2, 1), "{first:?}");
    assert!(first.near_misses.is_empty(), "{first:?}");

    // One transfer, each half with what its own bank said.
    let (out, back) = one_transfer(&home).await;
    assert_eq!(
        (out.amount, out.date.to_string().as_str()),
        (-42_000, "2026-03-05")
    );
    assert_eq!(
        (back.amount, back.date.to_string().as_str()),
        (42_000, "2026-03-06")
    );
    assert!(out.imported_id.is_some() && back.imported_id.is_some());
    assert_ne!(out.imported_id, back.imported_id);
    assert!(out.cleared && back.cleared && out.category.is_none());
    let found = summaries(&home.db, FILE).await.unwrap();
    assert_eq!(found.count(&out.id, Some(&back.id)), 1);
    assert_eq!(found.kind(&back.id, Some(&out.id)), Some(Kind::Transfer));

    // The same window again changes nothing.
    let again = synced(&sync, &id, "2026-03-11").await;
    assert_eq!((again.added.len(), again.transfers), (0, 0), "{again:?}");
    one_transfer(&home).await;

    let now = now_of(Tz::UTC, at("2026-03-12")).unwrap();
    let file = FileId::parse(FILE).unwrap();
    {
        let mut lease = home.budgets.lock(&file).await;
        let when = at("2026-03-12");
        let apart = split_apart(&home.db, &mut lease, &home.file, now, when, &out.id, None);
        apart.await.unwrap();
    }
    let third = synced(&sync, &id, "2026-03-13").await;
    assert_eq!((third.added.len(), third.transfers), (0, 0), "{third:?}");
    assert!(third.near_misses.is_empty(), "{third:?}");
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| row.transfer_id.is_none()));
    assert!(
        rows.iter()
            .all(|row| row.payee.is_some() && row.imported_id.is_some())
    );
    let distinct = DistinctPairs::load(&home.db, FILE).await.unwrap();
    assert!(distinct.is_distinct(&out.id, &back.id));
}

/// A row whose payee and bank text differ, as a bridge reports them.
fn described(id: &str, day: &str, amount: &str, payee: &str, text: &str) -> Value {
    json!({
        "id": id, "posted": at(day).timestamp(), "amount": amount, "description": text,
        "payee": payee,
    })
}

/// Checking at one institution and a card at another, each with these rows.
fn two_institutions(checking: Vec<Value>, card: Vec<Value>) -> Vec<Value> {
    let issuer = ("Kestrel Card", Some("kestrel.example.test"));
    vec![
        bank_account("ACT-1", "Everyday Checking", "1204.50", checking),
        bank_account_at(issuer.0, issuer.1, "ACT-2", "Kestrel Card", "-95.00", card),
    ]
}

/// The card records its payment; the paying bank's debit posts two days later and names the
/// issuer, with the payment said only in its bank text.
fn card_credit() -> Value {
    let text = "MOBILE PAYMENT - THANK YOU";
    described("C-1", "2026-03-05", "95.00", "Payment", text)
}

fn bank_debit() -> Value {
    let text = "KESTREL ACH PMT M1234 WEB ID: 000111";
    described("T-1", "2026-03-07", "-95.00", "Kestrel Credit Card", text)
}

#[tokio::test]
async fn transfer_to_a_card_at_another_institution_is_linked_two_days_apart() {
    // Whichever account is imported first, the one candidate on each side is linked.
    for links in [BOTH, [("ACT-2", CARD), ("ACT-1", ACCOUNT)]] {
        let (home, bank) = (Home::new().await, FakeBank::start().await);
        let sync = service(&home);
        let id = linked(&home, &bank, &sync, &links).await;
        bank.set_accounts(two_institutions(vec![bank_debit()], vec![card_credit()]));
        let first = synced(&sync, &id, "2026-03-10").await;
        assert_eq!((first.added.len(), first.transfers), (2, 1), "{first:?}");
        assert!(first.near_misses.is_empty(), "{links:?} {first:?}");
        let (out, back) = one_transfer(&home).await;
        assert_eq!((out.amount, back.amount), (-9_500, 9_500));
        assert!(out.category.is_none() && back.category.is_none());
    }
}

#[tokio::test]
async fn transfer_twins_that_neither_bank_words_as_a_payment_are_asked_about() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    // Opposite amounts alone are not enough: a bare "Payment" and an issuer's name say
    // nothing a refund and a purchase of one price would not.
    let debit = described(
        "T-1",
        "2026-03-07",
        "-95.00",
        "Kestrel Credit Card",
        "KESTREL CC",
    );
    let credit = described("C-1", "2026-03-05", "95.00", "Payment", "PAYMENT");
    bank.set_accounts(two_institutions(vec![debit], vec![credit]));
    let first = synced(&sync, &id, "2026-03-10").await;
    assert_eq!((first.added.len(), first.transfers), (2, 0), "{first:?}");
    let asked = &first.near_misses;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].is_transfer);
    let rows = home.transactions().await;
    assert!(rows.iter().all(|row| row.transfer_id.is_none()), "{rows:?}");
}

#[tokio::test]
async fn transfer_whose_debit_posts_after_the_cards_sync_is_linked_when_it_arrives() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    bank.set_accounts(two_institutions(Vec::new(), vec![card_credit()]));
    let first = synced(&sync, &id, "2026-03-06").await;
    assert_eq!((first.added.len(), first.transfers), (1, 0), "{first:?}");

    bank.set_accounts(two_institutions(vec![bank_debit()], vec![card_credit()]));
    let second = synced(&sync, &id, "2026-03-08").await;
    assert_eq!((second.added.len(), second.transfers), (1, 1), "{second:?}");
    one_transfer(&home).await;
}

#[tokio::test]
async fn transfer_twins_with_two_candidates_are_asked_about_and_not_linked() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    let second = bank_transaction("T-2", "2026-03-06", "-420.00", "Harbor Card Autopay");
    bank.set_accounts(reported(vec![paid_out(), second], vec![paid_in()]));
    let first = synced(&sync, &id, "2026-03-10").await;
    assert_eq!((first.added.len(), first.transfers), (3, 0), "{first:?}");
    let rows = home.transactions().await;
    assert!(rows.iter().all(|row| row.transfer_id.is_none()), "{rows:?}");
    // The card's row is offered with the closer of the two, as a transfer.
    let card = row_in(&home, CARD).await[0].id.clone();
    let asked = &first.near_misses;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].is_transfer && asked[0].bank_transaction == card);
    let twin = home
        .transaction(&asked[0].entered_transaction)
        .await
        .unwrap();
    assert_eq!(twin.date.to_string(), "2026-03-06");
}

#[tokio::test]
async fn transfer_twin_in_an_account_no_bank_feeds_is_asked_about_and_not_linked() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH[..1]).await;
    // A row of another amount is no twin, however close its day.
    home.enter_in(CARD, "2026-03-05", 41_900).await;
    let typed = home.enter_in(CARD, "2026-03-06", 42_000).await;
    bank.set_accounts(reported(vec![paid_out()], Vec::new()));
    let first = synced(&sync, &id, "2026-03-10").await;
    assert_eq!((first.added.len(), first.transfers), (1, 0), "{first:?}");
    let asked = &first.near_misses;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(asked[0].is_transfer && asked[0].entered_transaction == typed);
    assert_eq!(asked[0].bank_transaction, first.added[0]);
    assert!(
        home.transaction(&typed)
            .await
            .unwrap()
            .transfer_id
            .is_none()
    );
}

/// A rule that transfers matching bank text to the card and categorizes a budget crossing.
async fn autopay_rule(home: &Home) {
    let payee = {
        let now = now_of(Tz::UTC, at("2026-03-02")).unwrap();
        let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&home.file, now.millis).await.unwrap();
        let all = payees(budget.db()).await.unwrap();
        let of_card = |payee: &fgbudget_actual_queries::Payee| {
            payee.transfer_account.as_deref() == Some(CARD)
        };
        all.into_iter().find(of_card).unwrap().id
    };
    let conditions =
        json!([{"field": "imported_description", "op": "matches", "value": "^(?:Harbor Card)"}]);
    let actions = json!([{"op": "set", "field": "description", "value": payee}, {"op":"set","field":"category","value":fgbudget_bridge_fixtures::FOOD}]);
    let rule = RuleRow {
        stage: None,
        conditions_op: "and".to_owned(),
        conditions: conditions.to_string(),
        actions: actions.to_string(),
    };
    let changes = create_rule(&new_id(), &rule).unwrap();
    home.apply(&changes, at("2026-03-02")).await;
}

#[tokio::test]
async fn transfer_made_by_a_rule_takes_the_other_sides_later_import_as_its_half() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    autopay_rule(&home).await;
    bank.set_accounts(reported(vec![paid_out()], Vec::new()));
    let first = synced(&sync, &id, "2026-03-07").await;
    assert_eq!((first.added.len(), first.transfers), (1, 0), "{first:?}");
    // The rule's payee made the row a transfer: its other half waits in the card account.
    let (_, written) = one_transfer(&home).await;
    assert!(written.imported_id.is_none() && !written.cleared && written.category.is_none());

    bank.set_accounts(reported(vec![paid_out()], vec![paid_in()]));
    let second = synced(&sync, &id, "2026-03-10").await;
    assert!(second.added.is_empty(), "{second:?}");
    assert_eq!(second.transfers, 0, "{second:?}");
    let (out, back) = one_transfer(&home).await;
    assert_eq!(
        back.id, written.id,
        "the half the rule wrote took the bank's row"
    );
    assert!(back.imported_id.is_some() && back.cleared);
    assert_eq!(
        (back.amount, back.date.to_string().as_str()),
        (42_000, "2026-03-06")
    );
    assert_eq!(out.amount, -42_000);
}

#[tokio::test]
async fn transfer_made_by_a_rule_in_one_sync_with_both_sides_ends_as_one_transfer() {
    // Whichever account is imported first, the budget ends with one transfer and no
    // second row in the card account.
    for links in [BOTH, [BOTH[1], BOTH[0]]] {
        let (home, bank) = (Home::new().await, FakeBank::start().await);
        let sync = service(&home);
        let id = linked(&home, &bank, &sync, &links).await;
        autopay_rule(&home).await;
        bank.set_accounts(reported(vec![paid_out()], vec![paid_in()]));
        let first = synced(&sync, &id, "2026-03-10").await;
        assert_eq!(first.transfers, 0, "{links:?} {first:?}");
        let (out, back) = one_transfer(&home).await;
        assert!(
            out.imported_id.is_some() && back.imported_id.is_some(),
            "{links:?}"
        );
        assert!(back.cleared && back.amount == 42_000, "{links:?} {back:?}");
        let again = synced(&sync, &id, "2026-03-11").await;
        assert!(
            again.added.is_empty() && again.near_misses.is_empty(),
            "{again:?}"
        );
        one_transfer(&home).await;
    }
}

async fn confirm(
    home: &Home,
    source: &str,
    account: &str,
    other: Option<&str>,
    day: &str,
) -> Result<(), fgbudget_merge::MergeError> {
    let at = at(day);
    let now = now_of(Tz::UTC, at).unwrap();
    let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
    let choice = fgbudget_merge::TransferChoice {
        account,
        other,
        category: None,
    };
    fgbudget_merge::confirm_transfer(
        &home.db,
        &mut lease,
        &home.file,
        (now, at),
        (source, choice),
        &fgbudget_merge::MergedBy::User("fixture".into()),
        5,
    )
    .await
}
async fn undo(home: &Home, id: &str, day: &str) {
    let at = at(day);
    let now = now_of(Tz::UTC, at).unwrap();
    let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
    split_apart(&home.db, &mut lease, &home.file, now, at, id, None)
        .await
        .unwrap();
}

#[tokio::test]
async fn one_sided_payment_in_either_direction_absorbs_only_its_own_bank_half() {
    for from_card in [true, false] {
        let (home, bank) = (Home::new().await, FakeBank::start().await);
        let sync = service(&home);
        let id = linked(&home, &bank, &sync, &BOTH).await;
        let (initial, other) = if from_card {
            (reported(vec![], vec![paid_in()]), ACCOUNT)
        } else {
            (reported(vec![paid_out()], vec![]), CARD)
        };
        bank.set_accounts(initial);
        let first = synced(&sync, &id, "2026-03-07").await;
        let source = &first.added[0];
        let original = home.transaction(source).await.unwrap();
        confirm(&home, source, other, None, "2026-03-07")
            .await
            .unwrap();
        let written = home.transaction(source).await.unwrap().transfer_id.unwrap();
        let future = home.transaction(&written).await.unwrap();
        assert!(!future.cleared && future.imported_id.is_none());
        confirm(&home, source, other, None, "2026-03-07")
            .await
            .unwrap();
        confirm(&home, source, other, Some(&written), "2026-03-07")
            .await
            .unwrap();
        assert_eq!(home.transactions().await.len(), 2);
        bank.set_accounts(reported(vec![paid_out()], vec![paid_in()]));
        let second = synced(&sync, &id, "2026-03-10").await;
        assert!(
            second.added.is_empty() && second.near_misses.is_empty(),
            "{second:?}"
        );
        let (out, back) = one_transfer(&home).await;
        assert!(out.cleared && back.cleared && out.imported_id != back.imported_id);
        let peer = home.transaction(&written).await.unwrap();
        let same = home.transaction(source).await.unwrap();
        assert!(peer.imported_id.is_some());
        assert_eq!(
            (same.imported_id, same.imported_payee, same.date),
            (original.imported_id, original.imported_payee, original.date)
        );
        assert_eq!(
            summaries(&home.db, FILE)
                .await
                .unwrap()
                .count(source, Some(&written)),
            1
        );
        let again = synced(&sync, &id, "2026-03-11").await;
        assert!(again.added.is_empty() && again.near_misses.is_empty());
        undo(&home, &written, "2026-03-15").await;
        let rows = home.transactions().await;
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|r| r.transfer_id.is_none() && r.imported_id.is_some())
        );
    }
}

#[tokio::test]
async fn undo_before_import_removes_the_generated_peer_and_ambiguous_rows_need_an_explicit_choice()
{
    let home = Home::new().await;
    home.account(CARD, "Card", at("2026-03-01")).await;
    let source = home.enter_in(CARD, "2026-03-05", 42_000).await;
    confirm(&home, &source, ACCOUNT, None, "2026-03-05")
        .await
        .unwrap();
    let peer = home
        .transaction(&source)
        .await
        .unwrap()
        .transfer_id
        .unwrap();
    undo(&home, &peer, "2026-03-05").await;
    assert!(home.transaction(&peer).await.is_none());
    assert!(
        home.transaction(&source)
            .await
            .unwrap()
            .transfer_id
            .is_none()
    );
    let a = home.enter_in(ACCOUNT, "2026-03-05", -42_000).await;
    let b = home.enter_in(ACCOUNT, "2026-03-06", -42_000).await;
    assert!(matches!(
        confirm(&home, &source, ACCOUNT, None, "2026-03-07").await,
        Err(fgbudget_merge::MergeError::Conflict(_))
    ));
    confirm(&home, &source, ACCOUNT, Some(&b), "2026-03-07")
        .await
        .unwrap();
    confirm(&home, &source, ACCOUNT, Some(&b), "2026-03-07")
        .await
        .unwrap();
    assert!(
        confirm(&home, &source, ACCOUNT, Some(&a), "2026-03-07")
            .await
            .is_err()
    );
    assert_eq!(home.transactions().await.len(), 3);
    assert!(home.transaction(&a).await.unwrap().transfer_id.is_none());
}

#[tokio::test]
async fn two_expected_equal_payments_do_not_silently_take_the_same_bank_debit() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    // Multiple expected peers can be created by ordinary transfer entry or two separate card rows.
    let first = home.enter_in(CARD, "2026-03-05", 42_000).await;
    let second = home.enter_in(CARD, "2026-03-06", 42_000).await;
    confirm(&home, &first, ACCOUNT, None, "2026-03-07")
        .await
        .unwrap();
    confirm(&home, &second, ACCOUNT, None, "2026-03-07")
        .await
        .unwrap();
    bank.set_accounts(reported(vec![paid_out()], vec![]));
    let result = synced(&sync, &id, "2026-03-10").await;
    assert_eq!(result.added.len(), 1);
    let out = row_in(&home, ACCOUNT).await;
    assert_eq!(out.len(), 3);
    assert_eq!(
        out.iter()
            .filter(|r| r.transfer_id.is_some() && r.imported_id.is_none())
            .count(),
        2
    );
    assert_eq!(
        out.iter()
            .filter(|r| r.transfer_id.is_none() && r.imported_id.is_some())
            .count(),
        1
    );
    assert!(synced(&sync, &id, "2026-03-11").await.added.is_empty());
}

#[tokio::test]
async fn broad_transfer_rule_keeps_the_original_payee_when_the_target_is_ineligible() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let sync = service(&home);
    let id = linked(&home, &bank, &sync, &BOTH).await;
    autopay_rule(&home).await;
    let self_payment = bank_transaction("C-2", "2026-03-08", "0.00", "Harbor Card balance");
    bank.set_accounts(vec![
        bank_account("ACT-1", "Everyday Checking", "0.00", vec![]),
        bank_account("ACT-2", "Harbor Card", "0.00", vec![self_payment]),
    ]);
    synced(&sync, &id, "2026-03-10").await;
    let rows = row_in(&home, CARD).await;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].transfer_id.is_none() && rows[0].payee.is_some());
    home.close_account(CARD, at("2026-03-11")).await;
    bank.set_accounts(reported(vec![paid_out()], Vec::new()));
    synced(&sync, &id, "2026-03-12").await;
    let rows = row_in(&home, ACCOUNT).await;
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0].transfer_id.is_none() && rows[0].imported_id.is_some() && rows[0].payee.is_some()
    );
}

#[tokio::test]
async fn transfer_rule_categorizes_only_the_on_budget_half_in_either_direction() {
    for offbudget in [ACCOUNT, CARD] {
        let (home, bank) = (Home::new().await, FakeBank::start().await);
        let sync = service(&home);
        let id = linked(&home, &bank, &sync, &BOTH).await;
        autopay_rule(&home).await;
        let now = now_of(Tz::UTC, at("2026-03-03")).unwrap();
        let changes = {
            let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
            let budget = lease.budget(&home.file, now.millis).await.unwrap();
            fgbudget_changes::set_account_on_budget(budget.db(), offbudget, false)
                .await
                .unwrap()
        };
        home.apply(&changes, at("2026-03-03")).await;
        bank.set_accounts(reported(vec![paid_out()], Vec::new()));
        synced(&sync, &id, "2026-03-07").await;
        let (source, peer) = one_transfer(&home).await;
        let (on, off) = if offbudget == ACCOUNT {
            (peer, source)
        } else {
            (source, peer)
        };
        assert_eq!(on.category.as_deref(), Some(fgbudget_bridge_fixtures::FOOD));
        assert_eq!(off.category, None);
    }
}
