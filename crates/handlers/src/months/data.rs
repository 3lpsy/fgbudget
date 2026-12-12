use std::collections::HashMap;

use fgbudget_actual_math::{ExpenseGroup, GroupFigures, MonthBudget, MonthSummary};
use fgbudget_actual_queries::CategoryGroup;
use fgbudget_wire::{
    ExpenseCategoryData, ExpenseGroupData, IncomeCategoryData, IncomeGroupData, MonthSummaryData,
};

/// The names of a budget's groups and categories, by id.
pub(crate) struct Names {
    names: HashMap<String, String>,
}

impl Names {
    pub fn new(groups: &[CategoryGroup]) -> Self {
        let mut names = HashMap::new();
        for group in groups {
            names.insert(group.id.clone(), group.name.clone());
            for category in &group.categories {
                names.insert(category.id.clone(), category.name.clone());
            }
        }
        Self { names }
    }

    pub fn of(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_default()
    }
}

pub(crate) fn summary_data(summary: &MonthSummary) -> MonthSummaryData {
    MonthSummaryData {
        total_income: summary.total_income,
        from_last_month: summary.from_last_month,
        income_available: summary.income_available,
        last_month_overspent: summary.last_month_overspent,
        total_budgeted: summary.total_budgeted,
        for_next_month: summary.for_next_month,
        held: summary.held,
        to_budget: summary.to_budget,
        total_spent: summary.total_spent,
        total_balance: summary.total_balance,
    }
}

/// The income of a month as one group. A budget has one income group; were there more, the
/// first names the row and all their categories are listed under it.
pub(crate) fn income_data(month: &MonthBudget, names: &Names) -> IncomeGroupData {
    let mut income = IncomeGroupData {
        id: String::new(),
        name: String::new(),
        received: 0,
        categories: Vec::new(),
    };
    for group in &month.groups {
        let GroupFigures::Income(group) = group else {
            continue;
        };
        if income.id.is_empty() {
            income.id = group.id.clone();
            income.name = names.of(&group.id);
        }
        income.received = income.received.saturating_add(group.received);
        for category in &group.categories {
            income.categories.push(IncomeCategoryData {
                id: category.id.clone(),
                name: names.of(&category.id),
                hidden: category.hidden,
                received: category.received,
            });
        }
    }
    income
}

/// What was spent per group and category id in the months before the one shown, newest
/// first, at most `views.average_months` of them.
pub(crate) struct History {
    months: Vec<HashMap<String, i64>>,
}

impl History {
    /// `earlier` is oldest first, as the months are computed.
    pub fn new(earlier: &[MonthBudget], average_months: u32) -> Self {
        let most = usize::try_from(average_months).unwrap_or(usize::MAX);
        let recent = earlier.iter().rev().take(most);
        let months = recent.map(|month| {
            let mut spent = HashMap::new();
            for group in &month.groups {
                if let GroupFigures::Expense(group) = group {
                    spent.insert(group.id.clone(), group.spent);
                    for category in &group.categories {
                        spent.insert(category.id.clone(), category.spent);
                    }
                }
            }
            spent
        });
        Self {
            months: months.collect(),
        }
    }

    /// Last month's spending: zero when the budget has no month before.
    pub fn previous(&self, id: &str) -> i64 {
        let last = self.months.first();
        last.and_then(|month| month.get(id).copied())
            .unwrap_or_default()
    }

    /// The mean over the months there are, toward zero.
    pub fn average(&self, id: &str) -> i64 {
        let spent = |month: &HashMap<String, i64>| month.get(id).copied().unwrap_or_default();
        let total = self
            .months
            .iter()
            .map(spent)
            .fold(0_i64, i64::saturating_add);
        total / i64::try_from(self.months.len().max(1)).unwrap_or(1)
    }
}

pub(crate) fn expense_group_data(
    group: &ExpenseGroup,
    names: &Names,
    history: &History,
) -> ExpenseGroupData {
    let categories = group.categories.iter().map(|category| ExpenseCategoryData {
        id: category.id.clone(),
        name: names.of(&category.id),
        hidden: category.hidden,
        budgeted: category.budgeted,
        spent: category.spent,
        balance: category.balance,
        carryover: category.carryover,
        previous_spent: history.previous(&category.id),
        average_spent: history.average(&category.id),
    });
    ExpenseGroupData {
        id: group.id.clone(),
        name: names.of(&group.id),
        hidden: group.hidden,
        budgeted: group.budgeted,
        spent: group.spent,
        balance: group.balance,
        previous_spent: history.previous(&group.id),
        average_spent: history.average(&group.id),
        categories: categories.collect(),
    }
}
