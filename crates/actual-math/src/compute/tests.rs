use std::collections::HashMap;

use serde::Deserialize;

use crate::{
    BudgetInput, BudgetRow, Category, ExpenseCategory, ExpenseGroup, Figure, Group, GroupFigures,
    HoldRow, IncomeCategory, IncomeGroup, MAX_AMOUNT, MathError, Month, MonthBudget, MonthSummary,
    SumRow, compute,
};

// Computed by upstream's client; see tests/compat/actual-math and PROTOCOL.md section 14.
const VECTORS: &str = include_str!("../../../../tests/vectors/actual_math.json");

#[derive(Deserialize)]
struct Vectors {
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize)]
struct Scenario {
    name: String,
    first_month: String,
    rows: Rows,
    months: Vec<ClientMonth>,
}

#[derive(Deserialize)]
struct Rows {
    category_groups: Vec<GroupRow>,
    categories: Vec<CategoryRow>,
    zero_budgets: Vec<ZeroBudget>,
    zero_budget_months: Vec<ZeroBudgetMonth>,
    category_month_sums: Vec<Sum>,
}

#[derive(Deserialize)]
struct GroupRow {
    id: String,
    is_income: i64,
    hidden: i64,
    tombstone: i64,
}

#[derive(Deserialize)]
struct CategoryRow {
    id: String,
    is_income: i64,
    cat_group: String,
    hidden: i64,
    tombstone: i64,
}

#[derive(Deserialize)]
struct ZeroBudget {
    month: i64,
    category: String,
    amount: Option<i64>,
    carryover: Option<i64>,
}

#[derive(Deserialize)]
struct ZeroBudgetMonth {
    id: String,
    buffered: i64,
}

#[derive(Deserialize)]
struct Sum {
    category: String,
    month: i64,
    amount: i64,
}

// The API's month object, plus `cells`: values the app reads that the API leaves out.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClientMonth {
    month: String,
    income_available: i64,
    last_month_overspent: i64,
    for_next_month: i64,
    total_budgeted: i64,
    to_budget: i64,
    from_last_month: i64,
    total_income: i64,
    total_spent: i64,
    total_balance: i64,
    cells: Cells,
    category_groups: Vec<ClientGroup>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cells {
    buffered_auto: i64,
    buffered_selected: i64,
    income_carryover: HashMap<String, bool>,
}

// An income group has `received` alone; an expense group the other three.
#[derive(Deserialize)]
struct ClientGroup {
    id: String,
    received: Option<i64>,
    budgeted: Option<i64>,
    spent: Option<i64>,
    balance: Option<i64>,
    categories: Vec<ClientCategory>,
}

#[derive(Deserialize)]
struct ClientCategory {
    id: String,
    received: Option<i64>,
    budgeted: Option<i64>,
    spent: Option<i64>,
    balance: Option<i64>,
    carryover: Option<bool>,
}

fn month(text: &str) -> Month {
    text.parse().unwrap()
}

// Builds the input the way a server would from its tables: live groups and categories only,
// every budget, sum and hold row as stored.
fn input(scenario: &Scenario) -> BudgetInput {
    let rows = &scenario.rows;
    BudgetInput {
        first_month: month(&scenario.first_month),
        last_month: month(&scenario.months.last().unwrap().month),
        groups: rows
            .category_groups
            .iter()
            .filter(|g| g.tombstone == 0)
            .map(|g| Group {
                id: g.id.clone(),
                is_income: g.is_income == 1,
                hidden: g.hidden == 1,
            })
            .collect(),
        categories: rows
            .categories
            .iter()
            .filter(|c| c.tombstone == 0)
            .map(|c| Category {
                id: c.id.clone(),
                group: c.cat_group.clone(),
                is_income: c.is_income == 1,
                hidden: c.hidden == 1,
            })
            .collect(),
        budgets: rows
            .zero_budgets
            .iter()
            .map(|b| BudgetRow {
                month: Month::from_yyyymm(b.month).unwrap(),
                category: b.category.clone(),
                amount: b.amount.unwrap_or(0),
                carryover: b.carryover == Some(1),
            })
            .collect(),
        sums: rows
            .category_month_sums
            .iter()
            .map(|s| SumRow {
                month: Month::from_yyyymm(s.month).unwrap(),
                category: s.category.clone(),
                amount: s.amount,
            })
            .collect(),
        holds: rows
            .zero_budget_months
            .iter()
            .map(|h| HoldRow {
                month: month(&h.id),
                buffered: h.buffered,
            })
            .collect(),
    }
}

// The client's month in this crate's types. `hidden` is not a figure, so it comes from the rows.
fn expected(client: &ClientMonth, rows: &Rows) -> MonthBudget {
    let is_group_hidden = |id: &str| {
        rows.category_groups
            .iter()
            .any(|g| g.id == id && g.hidden == 1)
    };
    let is_hidden = |id: &str| rows.categories.iter().any(|c| c.id == id && c.hidden == 1);
    let group = |g: &ClientGroup| match g.received {
        Some(received) => GroupFigures::Income(IncomeGroup {
            id: g.id.clone(),
            hidden: is_group_hidden(&g.id),
            received,
            categories: g
                .categories
                .iter()
                .map(|c| IncomeCategory {
                    id: c.id.clone(),
                    hidden: is_hidden(&c.id),
                    received: c.received.unwrap(),
                    auto_hold: client.cells.income_carryover[&c.id],
                })
                .collect(),
        }),
        None => GroupFigures::Expense(ExpenseGroup {
            id: g.id.clone(),
            hidden: is_group_hidden(&g.id),
            budgeted: g.budgeted.unwrap(),
            spent: g.spent.unwrap(),
            balance: g.balance.unwrap(),
            categories: g
                .categories
                .iter()
                .map(|c| ExpenseCategory {
                    id: c.id.clone(),
                    hidden: is_hidden(&c.id),
                    budgeted: c.budgeted.unwrap(),
                    spent: c.spent.unwrap(),
                    balance: c.balance.unwrap(),
                    carryover: c.carryover.unwrap(),
                })
                .collect(),
        }),
    };
    MonthBudget {
        month: month(&client.month),
        summary: MonthSummary {
            total_income: client.total_income,
            from_last_month: client.from_last_month,
            income_available: client.income_available,
            last_month_overspent: client.last_month_overspent,
            total_budgeted: client.total_budgeted,
            for_next_month: client.for_next_month,
            auto_hold: client.cells.buffered_auto,
            held: client.cells.buffered_selected,
            to_budget: client.to_budget,
            total_spent: client.total_spent,
            total_balance: client.total_balance,
        },
        groups: client.category_groups.iter().map(group).collect(),
    }
}

#[test]
fn every_month_of_every_scenario_matches_the_client() {
    let vectors: Vectors = serde_json::from_str(VECTORS).unwrap();
    let mut months = 0;
    for scenario in &vectors.scenarios {
        let computed = compute(&input(scenario)).unwrap();
        assert_eq!(computed.len(), scenario.months.len(), "{}", scenario.name);
        for (ours, client) in computed.iter().zip(&scenario.months) {
            assert_eq!(
                ours,
                &expected(client, &scenario.rows),
                "{} {}",
                scenario.name,
                client.month
            );
            months += 1;
        }
    }
    // A truncated file must not pass by having nothing to compare.
    assert_eq!((vectors.scenarios.len(), months), (16, 176));
}

fn small_input() -> BudgetInput {
    let jan = Month::new(2026, 1).unwrap();
    BudgetInput {
        first_month: jan,
        last_month: Month::new(2026, 2).unwrap(),
        groups: vec![
            Group {
                id: "living".into(),
                is_income: false,
                hidden: false,
            },
            Group {
                id: "income".into(),
                is_income: true,
                hidden: false,
            },
        ],
        categories: vec![
            Category {
                id: "food".into(),
                group: "living".into(),
                is_income: false,
                hidden: false,
            },
            Category {
                id: "pay".into(),
                group: "income".into(),
                is_income: true,
                hidden: false,
            },
        ],
        budgets: vec![BudgetRow {
            month: jan,
            category: "food".into(),
            amount: 40000,
            carryover: false,
        }],
        sums: vec![SumRow {
            month: jan,
            category: "pay".into(),
            amount: 300000,
        }],
        holds: vec![],
    }
}

#[test]
fn a_result_past_the_client_limit_is_an_error() {
    let mut input = small_input();
    input.budgets[0].amount = MAX_AMOUNT;
    assert!(compute(&input).is_ok());

    input.sums.push(SumRow {
        month: input.first_month,
        category: "food".into(),
        amount: 1,
    });
    let err = MathError::OutOfRange {
        month: input.first_month,
        figure: Figure::Balance,
    };
    assert_eq!(compute(&input), Err(err));

    // Past 64 bits as well: nothing wraps.
    input.budgets[0].amount = i64::MAX;
    input.sums[1].amount = i64::MAX;
    assert_eq!(
        compute(&input).unwrap_err(),
        MathError::OutOfRange {
            month: input.first_month,
            figure: Figure::Balance
        }
    );
}

#[test]
fn malformed_input_is_refused() {
    let jan = Month::new(2026, 1).unwrap();
    type Break = fn(&mut BudgetInput);
    let cases: [(Break, MathError); 7] = [
        (
            |i| i.last_month = Month::new(2025, 12).unwrap(),
            MathError::EmptyRange {
                first: Month::new(2026, 1).unwrap(),
                last: Month::new(2025, 12).unwrap(),
            },
        ),
        (|i| i.groups.truncate(1), MathError::NoIncomeGroup),
        (
            |i| i.groups.push(i.groups[0].clone()),
            MathError::DuplicateGroup {
                id: "living".into(),
            },
        ),
        (
            |i| i.categories.push(i.categories[0].clone()),
            MathError::DuplicateCategory { id: "food".into() },
        ),
        (
            |i| i.categories[0].is_income = true,
            MathError::KindMismatch { id: "food".into() },
        ),
        (
            |i| i.budgets.push(i.budgets[0].clone()),
            MathError::DuplicateBudgetRow {
                month: Month::new(2026, 1).unwrap(),
                category: "food".into(),
            },
        ),
        (
            |i| i.sums.push(i.sums[0].clone()),
            MathError::DuplicateSumRow {
                month: Month::new(2026, 1).unwrap(),
                category: "pay".into(),
            },
        ),
    ];
    for (break_it, error) in cases {
        let mut input = small_input();
        break_it(&mut input);
        assert_eq!(compute(&input), Err(error));
    }

    let mut input = small_input();
    input.holds = vec![
        HoldRow {
            month: jan,
            buffered: 1,
        },
        HoldRow {
            month: jan,
            buffered: 2,
        },
    ];
    assert_eq!(
        compute(&input),
        Err(MathError::DuplicateHoldRow { month: jan })
    );
}
