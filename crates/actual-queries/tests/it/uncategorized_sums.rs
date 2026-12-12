//! What the Uncategorized pseudo category adds up per month, edge by edge, and how a row
//! leaves it for a real category once it is filed.

use fgbudget_actual_file::{Metadata, create};
use fgbudget_actual_math::Month;
use fgbudget_actual_queries as queries;
use fgbudget_sync_core::{Budget, Change};
use fgbudget_sync_values::Value;
use queries::UncategorizedMonth;

const NODE: &str = "a1b2c3d4e5f60718";
const NOW: u64 = 1_795_000_000_000;
const CHECKING: &str = "acct-checking";
const SAVINGS: &str = "acct-savings";
const LOAN: &str = "acct-loan";
// The default budget's "Food".
const FOOD: &str = "541836f1-e756-4473-a5d0-6c1d3f06c7fa";
const GONE: &str = "category-gone";

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn one() -> Value {
    Value::Number(1.0)
}

fn columns(columns: &[(&str, Value)]) -> Vec<(String, Value)> {
    let owned = |(column, value): &(&str, Value)| ((*column).to_owned(), value.clone());
    columns.iter().map(owned).collect()
}

fn insert(table: &str, id: &str, values: &[(&str, Value)]) -> Change {
    Change::Insert {
        table: table.to_owned(),
        id: id.to_owned(),
        columns: columns(values),
    }
}

/// An account with the transfer payee a client gives it.
fn account(id: &str, name: &str, offbudget: bool) -> [Change; 3] {
    let payee = format!("payee-{id}");
    let flag = Value::Number(f64::from(u8::from(offbudget)));
    [
        insert("accounts", id, &[("name", text(name)), ("offbudget", flag)]),
        insert("payees", &payee, &[("transfer_acct", text(id))]),
        insert("payee_mapping", &payee, &[("targetId", text(&payee))]),
    ]
}

fn row(id: &str, account: &str, date: f64, amount: f64, extra: &[(&str, Value)]) -> Change {
    let mut values = vec![
        ("acct", text(account)),
        ("date", Value::Number(date)),
        ("amount", Value::Number(amount)),
    ];
    values.extend(extra.iter().cloned());
    insert("transactions", id, &values)
}

fn part(id: &str, amount: f64, category: Option<&str>) -> Change {
    let mut extra = vec![("isChild", one()), ("parent_id", text("split"))];
    extra.extend(category.map(|category| ("category", text(category))));
    row(id, CHECKING, 20_261_112.0, amount, &extra)
}

async fn ledger(dir: &std::path::Path) -> Budget {
    let metadata = Metadata::new("invented-uncategorized-1a", "Invented");
    let db = create(dir, &metadata).await.unwrap();
    let budget = Budget::open(db, NODE.parse().unwrap()).await.unwrap();
    let mut changes = Vec::new();
    changes.extend(account(CHECKING, "Checking", false));
    changes.extend(account(SAVINGS, "Savings", false));
    changes.extend(account(LOAN, "Loan", true));
    let to = |account: &str| ("description", text(&format!("payee-{account}")));
    let food = ("category", text(FOOD));
    changes.extend([
        // A deleted category: its rows read as having none.
        insert(
            "categories",
            GONE,
            &[("name", text("Gone")), ("tombstone", one())],
        ),
        insert("category_mapping", GONE, &[("transferId", text(GONE))]),
        // Counted: plain, not cleared, to an off-budget account, of a deleted category.
        row("plain", CHECKING, 20_261_103.0, -1200.0, &[]),
        row(
            "pending",
            CHECKING,
            20_261_104.0,
            -300.0,
            &[("cleared", Value::Number(0.0))],
        ),
        row("to-loan", CHECKING, 20_261_105.0, -400.0, &[to(LOAN)]),
        row(
            "orphan",
            CHECKING,
            20_261_106.0,
            -60.0,
            &[("category", text(GONE))],
        ),
        // Counted by its part without a category only.
        row(
            "split",
            CHECKING,
            20_261_112.0,
            -3000.0,
            &[("isParent", one())],
        ),
        part("split-filed", -1000.0, Some(FOOD)),
        part("split-open", -2000.0, None),
        // An inflow stands beside, never against, the outflows.
        row("inflow", CHECKING, 20_261_107.0, 700.0, &[]),
        row("october", CHECKING, 20_261_020.0, -150.0, &[]),
        // Not counted: filed, between on-budget accounts, off budget, a starting balance,
        // deleted, nothing.
        row("filed", CHECKING, 20_261_108.0, -500.0, &[food]),
        row(
            "to-savings",
            CHECKING,
            20_261_109.0,
            -1000.0,
            &[to(SAVINGS)],
        ),
        row(
            "from-checking",
            SAVINGS,
            20_261_109.0,
            1000.0,
            &[to(CHECKING)],
        ),
        row("loan-side", LOAN, 20_261_105.0, 400.0, &[to(CHECKING)]),
        row("loan-fee", LOAN, 20_261_110.0, -250.0, &[]),
        row(
            "opening",
            CHECKING,
            20_261_101.0,
            -900.0,
            &[("starting_balance_flag", one())],
        ),
        row(
            "deleted",
            CHECKING,
            20_261_111.0,
            -999.0,
            &[("tombstone", one())],
        ),
        row("zero", CHECKING, 20_261_113.0, 0.0, &[]),
    ]);
    let emitted = budget.emit(&changes, NOW).await.unwrap();
    emitted.commit().await.unwrap();
    budget
}

fn month(text: &str) -> Month {
    text.parse().unwrap()
}

async fn sums(budget: &Budget) -> Vec<UncategorizedMonth> {
    queries::uncategorized_month_sums(budget.db(), month("2026-09"), month("2026-12"))
        .await
        .unwrap()
}

async fn food_in_november(budget: &Budget) -> i64 {
    let november = month("2026-11");
    let rows = queries::category_month_sums(budget.db(), november, november)
        .await
        .unwrap();
    let food = rows.iter().find(|row| row.category == FOOD);
    food.map_or(0, |row| row.amount)
}

#[tokio::test]
async fn uncategorized_sums_keep_each_edge_and_split_outflows_from_inflows() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let expected = [
        UncategorizedMonth {
            month: month("2026-10"),
            spent: -150,
            spent_count: 1,
            received: 0,
            received_count: 0,
        },
        UncategorizedMonth {
            month: month("2026-11"),
            spent: -3960,
            spent_count: 5,
            received: 700,
            received_count: 1,
        },
    ];
    assert_eq!(sums(&budget).await, expected);
    // The count beside the client's own: it also lists the starting balance and the zero row.
    let listed = queries::uncategorized_count(budget.db()).await.unwrap();
    assert_eq!(listed, 9);
    let outside =
        queries::uncategorized_month_sums(budget.db(), month("2027-01"), month("2027-02"));
    assert!(outside.await.unwrap().is_empty());
    let backwards =
        queries::uncategorized_month_sums(budget.db(), month("2026-12"), month("2026-11"));
    assert!(backwards.await.is_err());
}

#[tokio::test]
async fn uncategorized_sums_hand_a_filed_row_to_its_category() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    assert_eq!(food_in_november(&budget).await, -1500);
    let file = |id: &str| Change::Update {
        table: "transactions".to_owned(),
        id: id.to_owned(),
        columns: columns(&[("category", text(FOOD))]),
    };
    let emitted = budget
        .emit(&[file("plain"), file("split-open")], NOW + 1)
        .await;
    emitted.unwrap().commit().await.unwrap();
    let november = sums(&budget).await[1];
    assert_eq!((november.spent, november.spent_count), (-760, 3));
    // What left the pseudo category is in the real one: the month's whole is unchanged.
    assert_eq!(food_in_november(&budget).await, -4700);
    assert_eq!(-3960 + -1500, november.spent + -4700);
}

#[tokio::test]
async fn uncategorized_top_payees_rank_the_same_outflows() {
    let dir = tempfile::tempdir().unwrap();
    let budget = ledger(dir.path()).await;
    let ranked = |from: Option<&str>, to: Option<&str>| {
        let day = |text: &str| text.parse::<queries::Date>().unwrap();
        let (from, to) = (from.map(day), to.map(day));
        let db = budget.db();
        async move {
            let found = queries::uncategorized_top_payees(db, from, to, 10).await;
            let rows = found.unwrap().into_iter();
            rows.map(|row| (row.payee, row.name, row.count, row.amount))
                .collect::<Vec<_>>()
        }
    };
    let loan = Some(format!("payee-{LOAN}"));
    let all = [
        (None, String::new(), 5, -3710),
        (loan.clone(), "Loan".to_owned(), 1, -400),
    ];
    assert_eq!(ranked(None, None).await, all);
    let november = [
        (None, String::new(), 4, -3560),
        (loan, "Loan".to_owned(), 1, -400),
    ];
    assert_eq!(
        ranked(Some("2026-11-01"), Some("2026-11-30")).await,
        november
    );
    let backwards = queries::uncategorized_top_payees(
        budget.db(),
        Some("2026-11-30".parse().unwrap()),
        Some("2026-11-01".parse().unwrap()),
        10,
    );
    assert!(backwards.await.is_err());
}
