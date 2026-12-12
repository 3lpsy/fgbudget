//! Dates no client writes, as a peer could still sync them: they must not fail the reads
//! every page depends on, nor stretch the budget back by centuries.

use fgbudget_actual_file::{Metadata, create};
use fgbudget_actual_math::{GroupFigures, Month};
use fgbudget_actual_queries as queries;
use fgbudget_sync_core::{Budget, Change};
use fgbudget_sync_values::Value;
use queries::Date;

const NODE: &str = "a1b2c3d4e5f60718";
const NOW: u64 = 1_795_000_000_000;
// The default budget's "Food".
const FOOD: &str = "541836f1-e756-4473-a5d0-6c1d3f06c7fa";

fn insert(table: &str, id: &str, columns: &[(&str, Value)]) -> Change {
    Change::Insert {
        table: table.to_owned(),
        id: id.to_owned(),
        columns: columns
            .iter()
            .map(|(column, value)| ((*column).to_owned(), value.clone()))
            .collect(),
    }
}

fn spent(id: &str, date: f64, amount: f64) -> Change {
    let columns = [
        ("acct", Value::String("acct-odd".to_owned())),
        ("date", Value::Number(date)),
        ("amount", Value::Number(amount)),
        ("category", Value::String(FOOD.to_owned())),
    ];
    insert("transactions", id, &columns)
}

fn food_spent(months: &[fgbudget_actual_math::MonthBudget]) -> i64 {
    let last = months.last().unwrap();
    let mut categories = last.groups.iter().flat_map(|group| match group {
        GroupFigures::Expense(group) => group.categories.as_slice(),
        GroupFigures::Income(_) => &[],
    });
    categories
        .find(|category| category.id == FOOD)
        .unwrap()
        .spent
}

#[tokio::test]
async fn odd_dates_fail_no_budget_read_and_count_in_no_month() {
    let dir = tempfile::tempdir().unwrap();
    let metadata = Metadata::new("invented-odd-dates-1a2b", "Invented");
    let db = create(dir.path(), &metadata).await.unwrap();
    let budget = Budget::open(db, NODE.parse().unwrap()).await.unwrap();
    let account = [
        ("name", Value::String("Checking".to_owned())),
        ("offbudget", Value::Number(0.0)),
    ];
    let changes = [
        insert("accounts", "acct-odd", &account),
        spent("sound", 20_260_305.0, -700.0),
        // A thirteenth month inside the range, and the first days of the calendar.
        spent("thirteenth", 20_261_301.0, -50.0),
        spent("ancient", 10_101.0, -9.0),
    ];
    let emitted = budget.emit(&changes, NOW).await.unwrap();
    emitted.commit().await.unwrap();

    let db = budget.db();
    let today: Date = "2026-11-17".parse().unwrap();
    let march: Month = "2026-03".parse().unwrap();
    let range = queries::budget_range(db, today).await.unwrap();
    // Three months before the earliest date a client could have written.
    assert_eq!(range.first, "2025-12".parse().unwrap(), "odd_dates range");
    let months = queries::budget_months(db, range.first, range.last)
        .await
        .unwrap();
    assert_eq!(months.len(), 24, "odd_dates months");
    let total: i64 = months.iter().map(|month| month.summary.total_spent).sum();
    assert_eq!(total, -700, "odd_dates total");
    let shown = queries::budget_months(db, range.first, march)
        .await
        .unwrap();
    assert_eq!(food_spent(&shown), -700, "odd_dates march");
    let one = queries::budget_month(db, march, today).await.unwrap();
    assert_eq!(one.summary.total_spent, -700, "odd_dates one month");
}
