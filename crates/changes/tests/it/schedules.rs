//! Schedules written through the builders and read back as a client reads them: the next date
//! as `v_schedules` computes it, the batch builders, and links to transactions.

use fgbudget_actual_file::{Metadata, create};
use fgbudget_actual_orm::{rule, schedule, transaction};
use fgbudget_actual_queries::{Date, stored_schedules};
use fgbudget_changes::{
    NewAccount, NewSchedule, NewTransaction, Now, RuleRow, add_transactions, advance_schedules,
    create_account, create_schedule, delete_schedules, link_schedules, set_schedule_next_date,
    unlink_schedules,
};
use fgbudget_sync_core::{Budget, Change};
use sea_orm::EntityTrait;

const NODE: &str = "a1b2c3d4e5f60718";
const BASE: u64 = 1_790_000_000_000;

fn now(step: u64) -> Now {
    Now {
        millis: BASE + step * 1000,
        today: Date::new(2026, 11, 17).unwrap(),
    }
}

async fn budget(dir: &std::path::Path) -> Budget {
    let metadata = Metadata::new("invented-schedules-1a2b3c", "Invented");
    let db = create(dir, &metadata).await.unwrap();
    Budget::open(db, NODE.parse().unwrap()).await.unwrap()
}

async fn emit(budget: &Budget, changes: &[Change], step: u64) {
    let emission = budget.emit(changes, now(step).millis).await.unwrap();
    emission.commit().await.unwrap();
}

fn monthly(id: &str, next: i64) -> NewSchedule {
    let conditions = r#"[{"op":"isapprox","field":"date","value":{"start":"2026-11-12",
        "frequency":"monthly","interval":1,"patterns":[],"skipWeekend":false,
        "weekendSolveMode":"after","endMode":"never"}},
        {"op":"isapprox","field":"amount","value":-1299}]"#;
    NewSchedule {
        id: id.to_owned(),
        rule_id: format!("{id}-rule"),
        next_id: format!("{id}-next"),
        name: None,
        rule: RuleRow {
            stage: None,
            conditions_op: "and".to_owned(),
            conditions: conditions.replace('\n', "").replace("        ", ""),
            actions: format!(r#"[{{"op":"link-schedule","value":"{id}"}}]"#),
        },
        next_date: Some(next),
    }
}

async fn next_dates(budget: &Budget) -> Vec<(String, Option<i64>)> {
    let stored = stored_schedules(budget.db()).await.unwrap();
    stored
        .into_iter()
        .map(|row| (row.id, row.next_date))
        .collect()
}

#[tokio::test]
async fn an_advance_moves_the_local_date_and_a_reset_moves_both() {
    let dir = tempfile::tempdir().unwrap();
    let budget = budget(dir.path()).await;
    for (step, id) in ["sched-a", "sched-b"].into_iter().enumerate() {
        let schedule = monthly(id, 20261112);
        let changes = create_schedule(budget.db(), &schedule, now(step as u64));
        emit(&budget, &changes.await.unwrap(), step as u64).await;
    }
    let moves = vec![
        ("sched-a".to_owned(), 20261212),
        ("sched-gone".to_owned(), 20261212),
    ];
    let advanced = advance_schedules(budget.db(), &moves, now(5))
        .await
        .unwrap();
    assert_eq!(advanced.len(), 1, "an unknown schedule is passed over");
    emit(&budget, &advanced, 5).await;
    let want = vec![
        ("sched-a".to_owned(), Some(20261212)),
        ("sched-b".to_owned(), Some(20261112)),
    ];
    assert_eq!(next_dates(&budget).await, want);

    // A reset stamps both dates anew, so the base date it writes is the one read.
    let reset = set_schedule_next_date(budget.db(), "sched-a", Some(20270112), true, now(6));
    emit(&budget, &reset.await.unwrap(), 6).await;
    assert_eq!(next_dates(&budget).await[0].1, Some(20270112));
}

#[tokio::test]
async fn links_take_live_transactions_and_a_delete_takes_rule_and_schedule() {
    let dir = tempfile::tempdir().unwrap();
    let budget = budget(dir.path()).await;
    let account = NewAccount {
        id: "acct-card".to_owned(),
        name: "Card".to_owned(),
        offbudget: false,
        balance: 0,
    };
    emit(
        &budget,
        &create_account(budget.db(), now(0), &account).await.unwrap(),
        0,
    )
    .await;
    let charge = |id: &str| NewTransaction {
        schedule: None,
        id: id.to_owned(),
        account: "acct-card".to_owned(),
        date: Date::new(2026, 11, 12).unwrap(),
        amount: -1299,
        payee: None,
        category: None,
        notes: None,
        cleared: true,
        imported_id: None,
        imported_payee: None,
        parts: Vec::new(),
    };
    let charges = [charge("tx-1"), charge("tx-2")];
    let added = add_transactions(budget.db(), now(1), &charges);
    emit(&budget, &added.await.unwrap(), 1).await;
    let made = create_schedule(budget.db(), &monthly("sched-a", 20261212), now(2)).await;
    let mut changes = made.unwrap();
    let links = vec![
        ("tx-1".to_owned(), "sched-a".to_owned()),
        ("tx-gone".to_owned(), "sched-a".to_owned()),
    ];
    // Linked in the emit that creates the schedule; a missing row is passed over.
    let linked = link_schedules(budget.db(), &links).await.unwrap();
    assert_eq!(linked.len(), 1);
    changes.extend(linked);
    emit(&budget, &changes, 2).await;
    let row = transaction::Entity::find_by_id("tx-1")
        .one(budget.db())
        .await;
    assert_eq!(row.unwrap().unwrap().schedule.as_deref(), Some("sched-a"));

    let ids = vec!["sched-a".to_owned(), "sched-gone".to_owned()];
    let mut taken = unlink_schedules(budget.db(), &ids).await.unwrap();
    taken.extend(delete_schedules(budget.db(), &ids).await.unwrap());
    emit(&budget, &taken, 3).await;
    let row = transaction::Entity::find_by_id("tx-1")
        .one(budget.db())
        .await;
    assert_eq!(row.unwrap().unwrap().schedule, None);
    let gone = schedule::Entity::find_by_id("sched-a")
        .one(budget.db())
        .await;
    assert_eq!(gone.unwrap().unwrap().tombstone, Some(1));
    let rule = rule::Entity::find_by_id("sched-a-rule")
        .one(budget.db())
        .await;
    assert_eq!(rule.unwrap().unwrap().tombstone, Some(1));
    assert!(next_dates(&budget).await.is_empty());
}

#[tokio::test]
async fn a_new_charge_validates_and_writes_its_schedule_link() {
    let dir = tempfile::tempdir().unwrap();
    let budget = budget(dir.path()).await;
    let account = NewAccount {
        id: "checking".to_owned(),
        name: "Checking".to_owned(),
        offbudget: false,
        balance: 0,
    };
    let changes = create_account(budget.db(), now(0), &account).await.unwrap();
    emit(&budget, &changes, 0).await;
    let mut charge = NewTransaction {
        id: "charge".to_owned(),
        account: account.id,
        date: Date::new(2026, 11, 12).unwrap(),
        amount: -1299,
        payee: None,
        category: None,
        notes: None,
        cleared: true,
        imported_id: None,
        imported_payee: None,
        schedule: Some("sched-a".to_owned()),
        parts: Vec::new(),
    };
    assert!(
        add_transactions(budget.db(), now(2), std::slice::from_ref(&charge))
            .await
            .is_err()
    );
    let changes = create_schedule(budget.db(), &monthly("sched-a", 20261212), now(1))
        .await
        .unwrap();
    emit(&budget, &changes, 1).await;
    let changes = add_transactions(budget.db(), now(2), std::slice::from_ref(&charge))
        .await
        .unwrap();
    emit(&budget, &changes, 2).await;
    let stored = transaction::Entity::find_by_id(&charge.id)
        .one(budget.db())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.schedule, charge.schedule);
    let removed = delete_schedules(budget.db(), &["sched-a".to_owned()])
        .await
        .unwrap();
    emit(&budget, &removed, 3).await;
    charge.id = "second-charge".to_owned();
    assert!(
        add_transactions(budget.db(), now(2), std::slice::from_ref(&charge))
            .await
            .is_err()
    );
    charge.schedule = Some(String::new());
    assert!(
        add_transactions(budget.db(), now(2), std::slice::from_ref(&charge))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn deleting_a_recurring_item_requires_its_independent_rule_links_to_be_removed() {
    use fgbudget_changes::{ChangeError, create_rule, delete_rule};
    let dir = tempfile::tempdir().unwrap();
    let budget = budget(dir.path()).await;
    let item = monthly("recurring", 20261212);
    let create = create_schedule(budget.db(), &item, now(1)).await.unwrap();
    emit(&budget, &create, 1).await;
    emit(&budget, &create_rule("other-rule", &item.rule).unwrap(), 2).await;

    assert!(matches!(
        delete_schedules(budget.db(), std::slice::from_ref(&item.id)).await,
        Err(ChangeError::Refused(_))
    ));
    let delete_link = delete_rule(budget.db(), "other-rule").await.unwrap();
    emit(&budget, &delete_link, 3).await;
    let removal = delete_schedules(budget.db(), std::slice::from_ref(&item.id))
        .await
        .unwrap();
    emit(&budget, &removal, 4).await;
    assert!(next_dates(&budget).await.is_empty());
}
