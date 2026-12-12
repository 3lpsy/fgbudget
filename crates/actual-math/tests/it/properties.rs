//! What must hold for any budget, checked over generated ones: no money appears or is lost
//! from one month to the next, and a month's figures depend only on the rows up to it.

use fgbudget_actual_math::{
    BudgetInput, BudgetRow, Category, ExpenseCategory, Group, GroupFigures, HoldRow, Month,
    MonthBudget, SumRow, compute,
};

const BUDGETS: u64 = 300;

/// A small repeatable generator (xorshift64*): the same budgets on every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.roll() % bound
    }

    fn is_under(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    /// From `low` up to, not including, `low + span`.
    fn amount(&mut self, low: i64, span: u64) -> i64 {
        low + i64::try_from(self.below(span)).unwrap()
    }
}

fn group(id: &str, is_income: bool) -> Group {
    Group {
        id: id.to_owned(),
        is_income,
        hidden: false,
    }
}

/// A budget of up to eight months: one or two income groups, up to three expense groups,
/// and rows for some of their months, overspending, rollover and holds among them.
fn budget(seed: u64) -> BudgetInput {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let first = Month::new(2026, 1 + u32::try_from(dice.below(12)).unwrap()).unwrap();
    let months: Vec<Month> = first.through(Month::new(2027, 12).unwrap()).collect();
    let months = &months[..1 + usize::try_from(dice.below(8)).unwrap()];

    let mut groups = vec![group("income", true)];
    if dice.is_under(30) {
        groups.push(group("side-income", true));
    }
    for index in 0..dice.below(4) {
        groups.push(group(&format!("expense-{index}"), false));
    }
    let mut categories = Vec::new();
    for group in &groups {
        for index in 0..=dice.below(3) {
            categories.push(Category {
                id: format!("{}-{index}", group.id),
                group: group.id.clone(),
                is_income: group.is_income,
                hidden: dice.is_under(10),
            });
        }
    }

    let (mut budgets, mut sums, mut holds) = (Vec::new(), Vec::new(), Vec::new());
    for &month in months {
        for category in &categories {
            if dice.is_under(60) {
                budgets.push(BudgetRow {
                    month,
                    category: category.id.clone(),
                    amount: dice.amount(0, 50_000),
                    carryover: dice.is_under(30),
                });
            }
            if dice.is_under(70) {
                let amount = if category.is_income {
                    dice.amount(0, 300_000)
                } else {
                    dice.amount(-60_000, 80_000)
                };
                sums.push(SumRow {
                    month,
                    category: category.id.clone(),
                    amount,
                });
            }
        }
        if dice.is_under(30) {
            holds.push(HoldRow {
                month,
                buffered: dice.amount(0, 20_000),
            });
        }
    }
    BudgetInput {
        first_month: first,
        last_month: months[months.len() - 1],
        groups,
        categories,
        budgets,
        sums,
        holds,
    }
}

/// What the month's on-budget transactions add up to: the income the budget counts and all
/// spending in expense categories.
fn flow(month: &MonthBudget) -> i64 {
    month.summary.total_income + month.summary.total_spent
}

#[test]
fn property_money_is_conserved_from_month_to_month() {
    for seed in 0..BUDGETS {
        let months = compute(&budget(seed)).unwrap();
        let mut cash = 0;
        for month in &months {
            // Everything that came in and went out so far is to budget, held, or in a
            // category: overspending forgiven in a category is charged to the next month.
            cash += flow(month);
            let summary = &month.summary;
            let placed = summary.to_budget + summary.held + summary.total_balance;
            assert_eq!(placed, cash, "seed {seed}, {}", month.month);
        }
    }
}

#[test]
fn property_totals_are_the_sums_of_their_rows() {
    for seed in 0..BUDGETS {
        for month in compute(&budget(seed)).unwrap() {
            let (mut budgeted, mut spent, mut balance) = (0, 0, 0);
            for group in &month.groups {
                let GroupFigures::Expense(group) = group else {
                    continue;
                };
                let rows = &group.categories;
                let label = format!("seed {seed}, {}, {}", month.month, group.id);
                let sum =
                    |figure: fn(&ExpenseCategory) -> i64| rows.iter().map(figure).sum::<i64>();
                assert_eq!(group.budgeted, sum(|row| row.budgeted), "{label}");
                assert_eq!(group.spent, sum(|row| row.spent), "{label}");
                assert_eq!(group.balance, sum(|row| row.balance), "{label}");
                budgeted += group.budgeted;
                spent += group.spent;
                balance += group.balance;
            }
            let summary = &month.summary;
            let label = format!("seed {seed}, {}", month.month);
            assert_eq!(summary.total_budgeted, -budgeted, "{label}");
            assert_eq!(summary.total_spent, spent, "{label}");
            assert_eq!(summary.total_balance, balance, "{label}");
            assert!(summary.last_month_overspent <= 0, "{label}");
        }
    }
}

#[test]
fn property_a_month_depends_only_on_the_rows_up_to_it() {
    for seed in 0..BUDGETS {
        let whole = budget(seed);
        let all = compute(&whole).unwrap();
        // Cut anywhere, the months before the cut are the same months.
        for (index, month) in all.iter().enumerate() {
            let mut cut = whole.clone();
            cut.last_month = month.month;
            let shorter = compute(&cut).unwrap();
            assert_eq!(shorter, all[..=index], "seed {seed}, cut {}", month.month);
        }
    }
}

#[test]
fn property_row_order_and_stray_rows_change_nothing() {
    for seed in 0..BUDGETS {
        let plain = budget(seed);
        let expected = compute(&plain).unwrap();
        let mut shuffled = plain.clone();
        shuffled.budgets.reverse();
        shuffled.sums.reverse();
        shuffled.holds.reverse();
        // A deleted category's rows and a month outside the range are still in the tables.
        let outside = Month::new(2025, 6).unwrap();
        shuffled.budgets.push(BudgetRow {
            month: plain.first_month,
            category: "deleted".to_owned(),
            amount: 77_000,
            carryover: true,
        });
        shuffled.sums.push(SumRow {
            month: plain.first_month,
            category: "deleted".to_owned(),
            amount: -33_000,
        });
        if let Some(category) = plain.categories.first() {
            shuffled.sums.push(SumRow {
                month: outside,
                category: category.id.clone(),
                amount: 55_000,
            });
        }
        shuffled.holds.push(HoldRow {
            month: outside,
            buffered: 9_000,
        });
        assert_eq!(compute(&shuffled).unwrap(), expected, "seed {seed}");
    }
}
