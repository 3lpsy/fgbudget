//! `tests/vectors/queries.json`: a budget upstream's client built, the rows it left, and what
//! that client reads back from them. The rows are loaded through sync-core; every query here
//! must read back the same.

use fgbudget_actual_file::{Metadata, create};
use fgbudget_actual_math::{GroupFigures, Month, MonthBudget};
use fgbudget_actual_queries as queries;
use fgbudget_sync_core::{Budget, Change};
use fgbudget_sync_values::Value;
use queries::{Date, Page, Transaction, TransactionFilter};
use sea_orm::{ConnectionTrait, DbBackend, Statement};
use serde_json::{Value as Json, json};

const VECTORS: &str = include_str!("../../../../tests/vectors/queries.json");
const NODE: &str = "a1b2c3d4e5f60718";

fn value(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Number(number) => Value::Number(number.as_f64().unwrap()),
        Json::String(text) => Value::String(text.clone()),
        other => panic!("not a cell: {other}"),
    }
}

/// A new budget holding exactly the scenario's rows: the default budget's rows are updated,
/// the rest inserted.
async fn load(dir: &std::path::Path, scenario: &Json, now: u64) -> Budget {
    let db = create(dir, &Metadata::new("invented-queries-1a2b3c", "Invented"))
        .await
        .unwrap();
    let budget = Budget::open(db, NODE.parse().unwrap()).await.unwrap();
    for (table, rows) in scenario["rows"].as_object().unwrap() {
        let mut changes = Vec::new();
        for row in rows.as_array().unwrap() {
            let id = row["id"].as_str().unwrap().to_owned();
            let columns: Vec<(String, Value)> = row
                .as_object()
                .unwrap()
                .iter()
                .filter(|(column, _)| *column != "id")
                .map(|(column, cell)| (column.clone(), value(cell)))
                .collect();
            let sql = format!(r#"SELECT 1 FROM "{table}" WHERE id = ?"#);
            let statement =
                Statement::from_sql_and_values(DbBackend::Sqlite, sql, [id.clone().into()]);
            let exists = budget
                .db()
                .query_one_raw(statement)
                .await
                .unwrap()
                .is_some();
            let table = table.clone();
            changes.push(if exists {
                Change::Update { table, id, columns }
            } else {
                Change::Insert { table, id, columns }
            });
        }
        if !changes.is_empty() {
            budget
                .emit(&changes, now)
                .await
                .unwrap()
                .commit()
                .await
                .unwrap();
        }
    }
    budget
}

fn date_json(date: Date) -> Json {
    json!(date.to_string())
}

fn transaction_json(t: &Transaction) -> Json {
    let parts: Vec<Json> = t
        .subtransactions
        .iter()
        .map(|s| json!({"id": s.id, "amount": s.amount, "category": s.category, "payee": s.payee, "transfer_id": s.transfer_id}))
        .collect();
    json!({
        "id": t.id, "is_parent": t.is_parent, "is_child": t.is_child, "date": date_json(t.date),
        "amount": t.amount, "payee": t.payee, "category": t.category, "notes": t.notes,
        "cleared": t.cleared, "reconciled": t.reconciled, "transfer_id": t.transfer_id,
        "imported_id": t.imported_id, "starting_balance_flag": t.starting_balance_flag,
        "subtransactions": parts,
    })
}

// The API's month object, with the cells the generator read beside it.
fn month_json(month: &MonthBudget) -> Json {
    let s = &month.summary;
    let mut income_carryover = serde_json::Map::new();
    let groups: Vec<Json> = month
        .groups
        .iter()
        .map(|group| match group {
            GroupFigures::Income(g) => {
                for c in &g.categories {
                    income_carryover.insert(c.id.clone(), json!(c.auto_hold));
                }
                let categories: Vec<Json> =
                    g.categories.iter().map(|c| json!({"id": c.id, "received": c.received})).collect();
                json!({"id": g.id, "received": g.received, "categories": categories})
            }
            GroupFigures::Expense(g) => {
                let categories: Vec<Json> = g
                    .categories
                    .iter()
                    .map(|c| json!({"id": c.id, "budgeted": c.budgeted, "spent": c.spent, "balance": c.balance, "carryover": c.carryover}))
                    .collect();
                json!({"id": g.id, "budgeted": g.budgeted, "spent": g.spent, "balance": g.balance, "categories": categories})
            }
        })
        .collect();
    json!({
        "month": month.month.to_string(), "incomeAvailable": s.income_available,
        "lastMonthOverspent": s.last_month_overspent, "forNextMonth": s.for_next_month,
        "totalBudgeted": s.total_budgeted, "toBudget": s.to_budget, "fromLastMonth": s.from_last_month,
        "totalIncome": s.total_income, "totalSpent": s.total_spent, "totalBalance": s.total_balance,
        "cells": {"bufferedAuto": s.auto_hold, "bufferedSelected": s.held, "incomeCarryover": income_carryover},
        "categoryGroups": groups,
    })
}

#[tokio::test]
async fn every_query_reads_back_what_the_client_reads() {
    let doc: Json = serde_json::from_str(VECTORS).unwrap();
    let now = doc["base_millis"].as_u64().unwrap();
    let today: Date = doc["today"].as_str().unwrap().parse().unwrap();
    for scenario in doc["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let budget = load(dir.path(), scenario, now).await;
        let db = budget.db();

        let accounts: Vec<Json> = queries::account_balances(db)
            .await
            .unwrap()
            .iter()
            .map(|b| {
                let a = &b.account;
                json!({"id": a.id, "name": a.name, "offbudget": a.offbudget, "closed": a.closed,
                       "total": b.total(), "cleared": b.cleared, "uncleared": b.uncleared})
            })
            .collect();
        assert_eq!(
            Json::Array(accounts),
            scenario["accounts"],
            "{name} accounts"
        );

        let groups: Vec<Json> = queries::category_groups(db)
            .await
            .unwrap()
            .iter()
            .map(|g| {
                let categories: Vec<Json> =
                    g.categories.iter().map(|c| json!({"id": c.id, "name": c.name, "hidden": c.hidden})).collect();
                json!({"id": g.id, "name": g.name, "is_income": g.is_income, "hidden": g.hidden, "categories": categories})
            })
            .collect();
        assert_eq!(
            Json::Array(groups),
            scenario["category_groups"],
            "{name} groups"
        );

        let payees: Vec<Json> = queries::payees(db)
            .await
            .unwrap()
            .iter()
            .map(|p| json!({"id": p.id, "name": p.name, "transfer_acct": p.transfer_account}))
            .collect();
        assert_eq!(Json::Array(payees), scenario["payees"], "{name} payees");

        for listed in scenario["transactions"].as_array().unwrap() {
            let account = listed["account"].as_str().unwrap();
            let filter = TransactionFilter {
                account: Some(account.to_owned()),
                ..Default::default()
            };
            // Small pages, so the cursor is crossed several times.
            let mut page = Page {
                limit: 4,
                after: None,
            };
            let mut got = Vec::new();
            loop {
                let found = queries::transactions(db, &filter, &page).await.unwrap();
                got.extend(found.transactions.iter().map(transaction_json));
                match found.next {
                    Some(next) => page.after = Some(next),
                    None => break,
                }
            }
            assert_eq!(
                Json::Array(got),
                listed["list"],
                "{name} transactions of {account}"
            );
        }

        let count = queries::uncategorized_count(db).await.unwrap();
        assert_eq!(
            json!(count),
            scenario["uncategorized"]["count"],
            "{name} uncategorized"
        );

        let want_months = scenario["months"].as_array().unwrap();
        let month_of = |m: &Json| m["month"].as_str().unwrap().parse::<Month>().unwrap();
        let first = month_of(&want_months[0]);
        let last = month_of(want_months.last().unwrap());
        let sums: Vec<Json> = queries::category_month_sums(db, first, last)
            .await
            .unwrap()
            .iter()
            .map(|s| json!({"category": s.category, "month": s.month.to_yyyymm(), "amount": s.amount}))
            .collect();
        assert_eq!(
            Json::Array(sums),
            scenario["category_month_sums"],
            "{name} sums"
        );

        // The API lists the months up to, not including, the last one it keeps.
        let range = queries::budget_range(db, today).await.unwrap();
        assert_eq!(
            range.first.to_string(),
            scenario["budget_months"]["first"],
            "{name}"
        );
        let listed_last = queries::shift_month(range.last, -1).unwrap();
        assert_eq!(
            listed_last.to_string(),
            scenario["budget_months"]["last"],
            "{name}"
        );
        assert_eq!(
            range.first, first,
            "{name}: the vector starts where the client does"
        );

        let months: Vec<Json> = queries::budget_months(db, range.first, last)
            .await
            .unwrap()
            .iter()
            .map(month_json)
            .collect();
        let want = scenario["months"].as_array().unwrap();
        assert_eq!(months.len(), want.len(), "{name} months");
        for (got, want) in months.iter().zip(want) {
            assert_eq!(got, want, "{name} month {}", want["month"]);
        }
        let one = queries::budget_month(db, "2026-03".parse().unwrap(), today)
            .await
            .unwrap();
        assert_eq!(
            month_json(&one),
            months[5],
            "{name}: one month computes as the run does"
        );
    }
}

#[tokio::test]
async fn import_lookups_find_by_id_and_by_window() {
    let doc: Json = serde_json::from_str(VECTORS).unwrap();
    let now = doc["base_millis"].as_u64().unwrap();
    let scenario = &doc["scenarios"][0];
    let dir = tempfile::tempdir().unwrap();
    let budget = load(dir.path(), scenario, now).await;
    let db = budget.db();

    let rent = queries::by_imported_id(db, "checking", "bank-0201", false)
        .await
        .unwrap();
    assert_eq!(rent.map(|t| t.id).as_deref(), Some("rent2"));
    assert!(
        queries::by_imported_id(db, "reserve", "bank-0201", false)
            .await
            .unwrap()
            .is_none()
    );

    let date = |text: &str| text.parse::<Date>().unwrap();
    let ids = |found: Vec<Transaction>| found.into_iter().map(|t| t.id).collect::<Vec<_>>();
    let near = queries::match_candidates(db, "checking", -120000, date("2026-02-06"), None)
        .await
        .unwrap();
    assert_eq!(ids(near), ["rent2"]);
    let edge = queries::match_candidates(db, "checking", -120000, date("2026-02-09"), None)
        .await
        .unwrap();
    assert_eq!(ids(edge), ["rent2"]);
    // Both carry an imported id and they differ: never a fuzzy match.
    let other = queries::match_candidates(
        db,
        "checking",
        -120000,
        date("2026-02-02"),
        Some("bank-9999"),
    )
    .await
    .unwrap();
    assert!(other.is_empty());
    let mixed = queries::transaction(db, "mixed").await.unwrap().unwrap();
    assert_eq!(mixed.subtransactions.len(), 3);
    assert_eq!(
        mixed.subtransactions[2].transfer_account.as_deref(),
        Some("reserve")
    );
    assert!(queries::transaction(db, "mistake").await.unwrap().is_none());

    let uncategorized = TransactionFilter {
        uncategorized: true,
        ..Default::default()
    };
    let page = Page {
        limit: 500,
        after: None,
    };
    let found = queries::transactions(db, &uncategorized, &page)
        .await
        .unwrap();
    let mut listed = ids(found.transactions);
    listed.sort();
    assert_eq!(
        listed,
        ["adjust", "hidden", "invest-nocat", "mixed", "nocat"]
    );

    let search = TransactionFilter {
        search: Some("GROCER".to_owned()),
        ..Default::default()
    };
    assert_eq!(
        ids(queries::transactions(db, &search, &page)
            .await
            .unwrap()
            .transactions),
        ["f2", "f1"]
    );
    let rules = queries::rules(db).await.unwrap();
    assert!(rules.is_empty());
}
