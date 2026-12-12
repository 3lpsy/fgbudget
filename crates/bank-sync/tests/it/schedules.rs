//! Schedule links survive bank imports, including a uniquely identified price change.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings};
use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FakeBank, Home, at, bank_account, bank_transaction};
use fgbudget_changes::{TransactionEdit, create_schedule, link_schedule};
use fgbudget_file_store::FileId;
use fgbudget_recurring::{Amount, Cadence, Draft, RecurringSettings, advances, load};
use fgbudget_simplefin::Limits;
use fgbudget_writes::{Tz, now_of};

async fn schedule(home: &Home, amount: i64) -> String {
    schedule_from(home, amount, "2026-03-01").await
}

async fn schedule_from(home: &Home, amount: i64, from: &str) -> String {
    let payee = home.payee("Invented Streaming", at("2026-03-01")).await;
    let draft = Draft {
        name: None,
        payee: Some(payee),
        account: Some(ACCOUNT.to_owned()),
        amount: Amount::About(amount),
        cadence: Cadence::Monthly,
        start: "2026-01-05".parse().unwrap(),
    };
    let new = draft.plan(from.parse().unwrap());
    let now = now_of(Tz::UTC, at("2026-03-01")).unwrap();
    let changes = {
        let id = FileId::parse(FILE).unwrap();
        let mut lease = home.budgets.lock(&id).await;
        let budget = lease.budget(&home.file, now.millis).await.unwrap();
        create_schedule(budget.db(), &new, now).await.unwrap()
    };
    home.apply(&changes, at("2026-03-01")).await;
    new.id
}

async fn link(home: &Home, transaction: &str, schedule: &str) {
    let changes = {
        let id = FileId::parse(FILE).unwrap();
        let mut lease = home.budgets.lock(&id).await;
        let budget = lease
            .budget(&home.file, at("2026-03-01").timestamp_millis() as u64)
            .await
            .unwrap();
        link_schedule(budget.db(), transaction, Some(schedule))
            .await
            .unwrap()
    };
    home.apply(&changes, at("2026-03-01")).await;
}

async fn linked(home: &Home, bank: &FakeBank) -> (Arc<BankSync>, String) {
    let sync = BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        SealKey::from_hex(&"5a".repeat(32)).unwrap(),
        Settings {
            include_pending: true,
            ..Settings::default()
        },
    )
    .unwrap();
    let connection = sync
        .connect(FILE, &bank.token(), at("2026-03-02"))
        .await
        .unwrap();
    sync.link_account(
        FILE,
        &connection.id,
        LinkInput {
            external_id: "ACT-1".to_owned(),
            external_name: "Invented Checking".to_owned(),
            account_id: ACCOUNT.to_owned(),
            sync_start: Some("2026-03-01".parse().unwrap()),
        },
        at("2026-03-02"),
    )
    .await
    .unwrap();
    (sync, connection.id)
}

async fn charge_and_check(amount: &str, is_price_up: bool) {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let id = schedule(&home, -1000).await;
    let old = home
        .enter("2026-03-01", -1000, Some("Invented Streaming"), None)
        .await;
    home.edit(
        &old,
        &TransactionEdit {
            date: Some("2026-02-05".parse().unwrap()),
            ..TransactionEdit::default()
        },
        at("2026-03-01"),
    )
    .await;
    link(&home, &old, &id).await;
    let (sync, connection) = linked(&home, &bank).await;
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![bank_transaction(
            "T-1",
            "2026-03-05",
            amount,
            "Invented Streaming",
        )],
    )]);
    let result = sync
        .sync_connection(&connection, at("2026-03-10"))
        .await
        .unwrap();
    assert_eq!(result.added.len(), 1, "{result:?}");
    let transaction = home.transaction(&result.added[0]).await.unwrap();
    assert_eq!(transaction.schedule.as_deref(), Some(id.as_str()));
    let file = FileId::parse(FILE).unwrap();
    let mut lease = home.budgets.lock(&file).await;
    let budget = lease
        .budget(&home.file, at("2026-03-10").timestamp_millis() as u64)
        .await
        .unwrap();
    let items = load(
        &home.db,
        budget.db(),
        FILE,
        "2026-03-10".parse().unwrap(),
        &RecurringSettings::default(),
    )
    .await
    .unwrap();
    let item = items.iter().find(|item| item.id == id).unwrap();
    assert_eq!(item.charges.len(), 2);
    assert_eq!(item.flags.is_price_up, is_price_up);
    assert_eq!(item.price_changes.len(), usize::from(is_price_up));
    assert_eq!(item.amount, Some(Amount::About(-1000)));
    let moved = advances(&items);
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].next.to_string(), "2026-04-05");
    drop(lease);
    let again = sync
        .sync_connection(&connection, at("2026-03-11"))
        .await
        .unwrap();
    assert!(again.added.is_empty(), "{again:?}");
    assert_eq!(
        home.transaction(&transaction.id).await.unwrap().schedule,
        Some(id)
    );
}

#[tokio::test]
async fn exact_schedule_match_reaches_history_and_advances_next_date() {
    charge_and_check("-10.00", false).await;
}

#[tokio::test]
async fn a_price_increase_outside_the_rule_band_reaches_history_and_flags() {
    charge_and_check("-13.00", true).await;
}

#[tokio::test]
async fn an_ambiguous_price_change_stays_unlinked() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    schedule(&home, -1000).await;
    schedule(&home, -2000).await;
    let (sync, connection) = linked(&home, &bank).await;
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![bank_transaction(
            "T-1",
            "2026-03-05",
            "-13.00",
            "Invented Streaming",
        )],
    )]);
    let result = sync
        .sync_connection(&connection, at("2026-03-10"))
        .await
        .unwrap();
    assert_eq!(result.added.len(), 1, "{result:?}");
    assert!(
        home.transaction(&result.added[0])
            .await
            .unwrap()
            .schedule
            .is_none()
    );
}

#[tokio::test]
async fn a_price_fallback_requires_the_payee_account_date_and_sign() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    schedule(&home, -1000).await;
    home.account("other", "Other Checking", at("2026-03-01"))
        .await;
    let (sync, connection) = linked(&home, &bank).await;
    sync.link_account(
        FILE,
        &connection,
        LinkInput {
            external_id: "ACT-2".to_owned(),
            external_name: "Other Checking".to_owned(),
            account_id: "other".to_owned(),
            sync_start: Some("2026-03-01".parse().unwrap()),
        },
        at("2026-03-02"),
    )
    .await
    .unwrap();
    bank.set_accounts(vec![
        bank_account(
            "ACT-1",
            "Invented Checking",
            "100.00",
            vec![
                bank_transaction("wrong-date", "2026-03-20", "-13.00", "Invented Streaming"),
                bank_transaction("wrong-payee", "2026-03-05", "-13.00", "Other Streaming"),
                bank_transaction("refund", "2026-03-05", "13.00", "Invented Streaming"),
            ],
        ),
        bank_account(
            "ACT-2",
            "Other Checking",
            "100.00",
            vec![bank_transaction(
                "wrong-account",
                "2026-03-05",
                "-13.00",
                "Invented Streaming",
            )],
        ),
    ]);
    let result = sync
        .sync_connection(&connection, at("2026-03-21"))
        .await
        .unwrap();
    assert_eq!(result.added.len(), 4, "{result:?}");
    for id in result.added {
        assert!(home.transaction(&id).await.unwrap().schedule.is_none());
    }
}

async fn date_mode(home: &Home, id: &str, enabled: bool) {
    let set = fgbudget_queries::RecurringItemSet {
        status: fgbudget_orm::recurring_item::Status::Active,
        origin: "manual".into(),
        category_id: None,
        is_set_aside: false,
        any_date: enabled,
    };
    fgbudget_queries::set_recurring_item(&home.db, (FILE, id), &set, at("2026-03-01"))
        .await
        .unwrap();
}

#[tokio::test]
async fn any_date_links_one_booked_bank_charge_and_preserves_the_forecast() {
    for (from, next) in [("2026-03-01", "2026-04-05"), ("2026-04-01", "2026-04-05")] {
        let (home, bank) = (Home::new().await, FakeBank::start().await);
        let target = schedule_from(&home, -1000, from).await;
        date_mode(&home, &target, true).await;
        let (sync, conn) = linked(&home, &bank).await;
        bank.set_accounts(vec![bank_account(
            "ACT-1",
            "Invented Checking",
            "100.00",
            vec![
                bank_transaction("bill", "2026-03-20", "-10.00", "Invented Streaming"),
                bank_transaction("other", "2026-03-20", "-25.00", "Invented Streaming"),
                bank_transaction("refund", "2026-03-20", "10.00", "Invented Streaming"),
                bank_transaction("merchant", "2026-03-20", "-10.00", "Invented Market"),
            ],
        )]);
        let result = sync.sync_connection(&conn, at("2026-03-21")).await.unwrap();
        assert_eq!(result.added.len(), 4);
        let file = FileId::parse(FILE).unwrap();
        let mut lease = home.budgets.lock(&file).await;
        let budget = lease
            .budget(&home.file, at("2026-03-21").timestamp_millis() as u64)
            .await
            .unwrap();
        let items = load(
            &home.db,
            budget.db(),
            FILE,
            "2026-03-21".parse().unwrap(),
            &RecurringSettings::default(),
        )
        .await
        .unwrap();
        let item = items.iter().find(|item| item.id == target).unwrap();
        assert_eq!(item.charges.len(), 1);
        assert_eq!(item.charges[0].amount, -1000);
        assert_eq!(item.next_due.unwrap().to_string(), next);
        drop(lease);
        let retry = sync.sync_connection(&conn, at("2026-03-22")).await.unwrap();
        assert!(retry.added.is_empty());
        assert_eq!(retry.updated, 0);
    }
}

#[tokio::test]
async fn overlapping_date_free_rules_do_not_pick_a_winner_or_revisit_existing_rows() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let first = schedule(&home, -1000).await;
    let second = schedule(&home, -1000).await;
    date_mode(&home, &first, true).await;
    date_mode(&home, &second, true).await;
    let (sync, conn) = linked(&home, &bank).await;
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![bank_transaction(
            "overlap",
            "2026-03-20",
            "-10.00",
            "Invented Streaming",
        )],
    )]);
    let result = sync.sync_connection(&conn, at("2026-03-21")).await.unwrap();
    assert_eq!(result.added.len(), 1);
    let id = &result.added[0];
    assert!(home.transaction(id).await.unwrap().schedule.is_none());
    date_mode(&home, &second, false).await;
    let retry = sync.sync_connection(&conn, at("2026-03-22")).await.unwrap();
    assert!(retry.added.is_empty());
    assert!(home.transaction(id).await.unwrap().schedule.is_none());
}

#[tokio::test]
async fn first_booking_uses_settled_payee_and_amount_to_match_an_unlinked_hold() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let target = schedule(&home, -1000).await;
    date_mode(&home, &target, true).await;
    let (sync, conn) = linked(&home, &bank).await;
    let mut hold = bank_transaction("same", "2026-03-19", "-1.00", "Temporary hold");
    hold["pending"] = true.into();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![hold],
    )]);
    let pending = sync.sync_connection(&conn, at("2026-03-19")).await.unwrap();
    assert_eq!(pending.added.len(), 1);
    let id = &pending.added[0];
    assert!(home.transaction(id).await.unwrap().schedule.is_none());
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![bank_transaction(
            "same",
            "2026-03-20",
            "-10.00",
            "Invented Streaming",
        )],
    )]);
    let posted = sync.sync_connection(&conn, at("2026-03-21")).await.unwrap();
    assert_eq!(posted.updated, 1);
    assert!(posted.added.is_empty());
    let row = home.transaction(id).await.unwrap();
    assert_eq!(
        (row.schedule.as_deref(), row.amount),
        (Some(target.as_str()), -1000)
    );
    let retry = sync.sync_connection(&conn, at("2026-03-22")).await.unwrap();
    assert_eq!(retry.updated, 0);
}

#[tokio::test]
async fn booking_preserves_the_schedule_already_linked_to_a_pending_charge() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let assigned = schedule(&home, -1000).await;
    let other = schedule(&home, -2000).await;
    date_mode(&home, &other, true).await;
    let (sync, conn) = linked(&home, &bank).await;
    let mut hold = bank_transaction("same", "2026-03-05", "-10.00", "Invented Streaming");
    hold["pending"] = true.into();
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![hold],
    )]);
    let pending = sync.sync_connection(&conn, at("2026-03-05")).await.unwrap();
    assert_eq!(pending.added.len(), 1);
    let id = &pending.added[0];
    assert_eq!(
        home.transaction(id).await.unwrap().schedule.as_deref(),
        Some(assigned.as_str())
    );
    let final_charge = bank_transaction("same", "2026-03-20", "-20.00", "Invented Streaming");
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Invented Checking",
        "100.00",
        vec![final_charge],
    )]);
    let posted = sync.sync_connection(&conn, at("2026-03-21")).await.unwrap();
    assert_eq!(posted.updated, 1);
    let stored = home.transaction(id).await.unwrap();
    assert_eq!(
        (stored.schedule.as_deref(), stored.amount),
        (Some(assigned.as_str()), -2000)
    );
}

#[tokio::test]
async fn metadata_failure_rolls_back_the_native_schedule_edit() {
    let home = Home::new().await;
    let id = schedule(&home, -1000).await;
    let file_id = FileId::parse(FILE).unwrap();
    let mut lease = home.budgets.lock(&file_id).await;
    let now = now_of(Tz::UTC, at("2026-03-02")).unwrap();
    let db = lease.budget(&home.file, now.millis).await.unwrap().db();
    let before = fgbudget_actual_queries::stored_schedule(db, &id)
        .await
        .unwrap()
        .unwrap();
    let changes = fgbudget_changes::rename_schedule(db, &id, Some("Other name"))
        .await
        .unwrap();
    let invalid = fgbudget_queries::RecurringItemSet {
        status: fgbudget_orm::recurring_item::Status::Active,
        origin: "unknown".into(),
        category_id: None,
        is_set_aside: false,
        any_date: true,
    };
    let record = fgbudget_queries::RecurringRecord::Set(id.clone(), invalid);
    assert!(
        lease
            .emit_recurring(&home.file, &changes, now.millis, record)
            .await
            .is_err()
    );
    let db = lease.budget(&home.file, now.millis).await.unwrap().db();
    assert_eq!(
        fgbudget_actual_queries::stored_schedule(db, &id)
            .await
            .unwrap(),
        Some(before)
    );
    assert!(
        fgbudget_queries::recurring_items(&home.db, FILE)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn ordinary_rules_combine_bank_text_amount_and_date_with_both_actions() {
    use fgbudget_bridge_fixtures::FOOD;
    use fgbudget_changes::{RuleRow, create_rule};
    use serde_json::json;

    for (mode, expected) in [
        ("and", [true, false, false, false]),
        ("or", [true, true, true, false]),
    ] {
        let (home, bank) = (Home::new().await, FakeBank::start().await);
        let target = schedule(&home, -1000).await;
        let calendar =
            fgbudget_recurring::recurs_for(Cadence::Monthly, "2026-01-05".parse().unwrap())
                .config();
        let rule = RuleRow {
            stage: None,
            conditions_op: mode.into(),
            conditions: json!([
                {"op":"contains", "field":"imported_description","type":"string","value":"cinema"},
                {"op":"isbetween", "field":"amount","type":"number","value":{"num1":-1100,"num2":-900}},
                {"op":"isapprox", "field":"date","type":"date","value":calendar,"fgbudgetScheduledDate":"near"}
            ]).to_string(),
            actions: json!([
                {"op":"set","field":"category","type":"id","value":FOOD},
                {"op":"link-schedule","field":null,"type":"id","value":target}
            ]).to_string(),
        };
        home.apply(
            &create_rule("cinema-rule", &rule).unwrap(),
            at("2026-03-01"),
        )
        .await;
        let (sync, conn) = linked(&home, &bank).await;
        let examples = [
            ("all", "2026-03-05", "-11.00", "Invented Cinema West"),
            ("only-date", "2026-03-05", "-60.00", "Invented Florist"),
            ("off-date", "2026-03-20", "-9.00", "Invented Cinema East"),
            ("none", "2026-03-20", "19.00", "Invented Market"),
        ];
        bank.set_accounts(vec![bank_account(
            "ACT-1",
            "Invented Checking",
            "100.00",
            examples
                .iter()
                .map(|(id, date, amount, payee)| bank_transaction(id, date, amount, payee))
                .collect(),
        )]);
        let result = sync.sync_connection(&conn, at("2026-03-21")).await.unwrap();
        assert_eq!(result.added.len(), examples.len());
        for id in result.added {
            let row = home.transaction(&id).await.unwrap();
            let index = examples
                .iter()
                .position(|example| row.imported_payee.as_deref() == Some(example.3))
                .unwrap();
            assert_eq!(
                row.schedule.as_deref(),
                expected[index].then_some(target.as_str()),
                "{mode} {}",
                examples[index].0
            );
            assert_eq!(
                row.category.as_deref(),
                expected[index].then_some(FOOD),
                "{mode} {}",
                examples[index].0
            );
        }
    }
}
