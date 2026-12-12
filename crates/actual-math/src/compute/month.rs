use super::amount::{checked, total};
use super::plan::{Cell, Plan, PlanGroup};
use crate::{
    ExpenseCategory, ExpenseGroup, Figure, GroupFigures, IncomeCategory, IncomeGroup, MathError,
    Month, MonthBudget, MonthSummary,
};

/// What a month hands to the next one, indexed like `Plan::categories`.
pub(crate) struct Carry {
    balance: Vec<i64>,
    carryover: Vec<bool>,
    to_budget: i64,
    held: i64,
}

impl Carry {
    /// The month before the first: nothing left over, no flag, nothing to budget or held.
    pub fn blank(categories: usize) -> Self {
        Self {
            balance: vec![0; categories],
            carryover: vec![false; categories],
            to_budget: 0,
            held: 0,
        }
    }
}

pub(crate) fn month_budget(
    plan: &Plan,
    month: Month,
    prev: &Carry,
) -> Result<(MonthBudget, Carry), MathError> {
    let out_of_range = |figure| move || MathError::OutOfRange { month, figure };
    let cells: Vec<Cell> = (0..plan.categories.len())
        .map(|c| plan.cell(month, c))
        .collect();
    let is_expense = |c: usize| !plan.categories[c].is_income;

    // A positive balance always carries in; a negative one only under last month's flag.
    let mut balance = vec![0; cells.len()];
    for c in (0..cells.len()).filter(|&c| is_expense(c)) {
        let carried = if prev.carryover[c] {
            prev.balance[c]
        } else {
            prev.balance[c].max(0)
        };
        balance[c] = total([cells[c].budgeted, cells[c].sum, carried])
            .ok_or_else(out_of_range(Figure::Balance))?;
    }

    let mut groups = Vec::with_capacity(plan.groups.len());
    let (mut budgeted, mut spent, mut balances) = (Vec::new(), Vec::new(), Vec::new());
    let mut total_income = 0;
    for (index, group) in plan.groups.iter().enumerate() {
        let sum = total(group.categories.iter().map(|&c| cells[c].sum));
        if group.group.is_income {
            let received = sum.ok_or_else(out_of_range(Figure::GroupReceived))?;
            if index == plan.income_group {
                total_income = received;
            }
            groups.push(GroupFigures::Income(income_group(
                plan, group, &cells, received,
            )));
        } else {
            let figures = ExpenseGroup {
                id: group.group.id.clone(),
                hidden: group.group.hidden,
                budgeted: total(group.categories.iter().map(|&c| cells[c].budgeted))
                    .ok_or_else(out_of_range(Figure::GroupBudgeted))?,
                spent: sum.ok_or_else(out_of_range(Figure::GroupSpent))?,
                balance: total(group.categories.iter().map(|&c| balance[c]))
                    .ok_or_else(out_of_range(Figure::GroupBalance))?,
                categories: group
                    .categories
                    .iter()
                    .map(|&c| expense_category(plan, c, cells[c], balance[c]))
                    .collect(),
            };
            budgeted.push(figures.budgeted);
            spent.push(figures.spent);
            balances.push(figures.balance);
            groups.push(GroupFigures::Expense(figures));
        }
    }

    let from_last_month =
        total([prev.to_budget, prev.held]).ok_or_else(out_of_range(Figure::FromLastMonth))?;
    let income_available =
        total([total_income, from_last_month]).ok_or_else(out_of_range(Figure::IncomeAvailable))?;
    // Overspending without the flag was forgiven in the category; it is charged here instead.
    let overspent = (0..cells.len())
        .filter(|&c| is_expense(c) && !prev.carryover[c])
        .map(|c| prev.balance[c].min(0));
    let last_month_overspent =
        total(overspent).ok_or_else(out_of_range(Figure::LastMonthOverspent))?;
    let total_budgeted = -total(budgeted).ok_or_else(out_of_range(Figure::TotalBudgeted))?;
    let for_next_month = plan.hold(month);
    let flagged_income = (0..cells.len())
        .filter(|&c| !is_expense(c) && cells[c].carryover)
        .map(|c| cells[c].sum);
    let auto_hold = total(flagged_income).ok_or_else(out_of_range(Figure::AutoHold))?;
    // A hold set by hand replaces the automatic one; it does not add to it.
    let held = if for_next_month != 0 {
        for_next_month
    } else {
        auto_hold
    };
    let to_budget = checked(
        i128::from(income_available)
            + i128::from(last_month_overspent)
            + i128::from(total_budgeted)
            - i128::from(held),
    )
    .ok_or_else(out_of_range(Figure::ToBudget))?;

    let summary = MonthSummary {
        total_income,
        from_last_month,
        income_available,
        last_month_overspent,
        total_budgeted,
        for_next_month,
        auto_hold,
        held,
        to_budget,
        total_spent: total(spent).ok_or_else(out_of_range(Figure::TotalSpent))?,
        total_balance: total(balances).ok_or_else(out_of_range(Figure::TotalBalance))?,
    };
    let carry = Carry {
        balance,
        carryover: cells.iter().map(|cell| cell.carryover).collect(),
        to_budget,
        held,
    };
    Ok((
        MonthBudget {
            month,
            summary,
            groups,
        },
        carry,
    ))
}

fn income_group(plan: &Plan, group: &PlanGroup, cells: &[Cell], received: i64) -> IncomeGroup {
    let category = |&c: &usize| IncomeCategory {
        id: plan.categories[c].id.clone(),
        hidden: plan.categories[c].hidden,
        received: cells[c].sum,
        auto_hold: cells[c].carryover,
    };
    IncomeGroup {
        id: group.group.id.clone(),
        hidden: group.group.hidden,
        received,
        categories: group.categories.iter().map(category).collect(),
    }
}

fn expense_category(plan: &Plan, c: usize, cell: Cell, balance: i64) -> ExpenseCategory {
    ExpenseCategory {
        id: plan.categories[c].id.clone(),
        hidden: plan.categories[c].hidden,
        budgeted: cell.budgeted,
        spent: cell.sum,
        balance,
        carryover: cell.carryover,
    }
}
