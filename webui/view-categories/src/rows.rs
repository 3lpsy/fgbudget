//! The page's rows, put together from what five calls answer. Nothing here draws.
use fgbudget_webui_model::{
    ActionField, BudgetMonth, Category, CategoryGroup, CategoryUsage, Rule, SpendingReport,
};

/// One category's row. Figures are `None` until the month has loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Line {
    pub category: Category,
    /// Expense only: income is not budgeted.
    pub budgeted: Option<i64>,
    /// Spent, or received for income. Positive is the usual way.
    pub moved: Option<i64>,
    pub balance: Option<i64>,
    /// What it spent in each of the last months, oldest first. Empty for income.
    pub history: Vec<i64>,
    pub month_count: u32,
    pub is_declared: bool,
    /// Declared, and changed here since: the declaration no longer writes over it.
    pub is_edited: bool,
    /// How many rules file into it.
    pub rules: usize,
}

impl Line {
    /// The mean of `history`, or nothing without one.
    pub fn average(&self) -> Option<i64> {
        let months = i64::try_from(self.history.len()).ok().filter(|n| *n > 0)?;
        Some(self.history.iter().sum::<i64>() / months)
    }
}

/// A group with its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Block {
    pub group: CategoryGroup,
    pub is_declared: bool,
    /// Declared, and changed here since: the declaration no longer writes over it.
    pub is_edited: bool,
    /// The budget's savings goal counts this group.
    pub has_goal: bool,
    pub lines: Vec<Line>,
}

impl Block {
    fn sum(&self, of: impl Fn(&Line) -> Option<i64>) -> Option<i64> {
        let found: Vec<i64> = self.lines.iter().filter_map(of).collect();
        (!found.is_empty()).then(|| found.iter().sum())
    }

    pub fn budgeted(&self) -> Option<i64> {
        self.sum(|line| line.budgeted)
    }

    pub fn moved(&self) -> Option<i64> {
        self.sum(|line| line.moved)
    }

    pub fn balance(&self) -> Option<i64> {
        self.sum(|line| line.balance)
    }
}

/// How many rules set each category.
fn rules_into(rules: &[Rule], category_id: &str) -> usize {
    let files = |rule: &&Rule| {
        let mut actions = rule.actions.iter();
        actions.any(|action| action.field == ActionField::Category && action.value == category_id)
    };
    rules.iter().filter(files).count()
}

/// Every group with its categories: the expense groups in the budget's order, then income.
pub(crate) fn blocks(
    groups: &[CategoryGroup],
    month: Option<&BudgetMonth>,
    usage: Option<&CategoryUsage>,
    report: Option<&SpendingReport>,
    rules: &[Rule],
) -> Vec<Block> {
    let line = |category: &Category, is_income: bool| {
        let expense = month.and_then(|month| month.category(&category.id));
        let income = month.and_then(|month| {
            let mut all = month.income.categories.iter();
            all.find(|one| one.id == category.id)
        });
        let series = report.and_then(|report| {
            let mut all = report.categories.iter();
            all.find(|series| series.category_id == category.id)
        });
        let months = report.map_or(0, |report| report.months.len());
        let history = match (is_income, series) {
            (true, _) => Vec::new(),
            (false, Some(series)) => series.spent.clone(),
            // The report leaves out a category that spent nothing: its months are zeros.
            (false, None) => vec![0; months],
        };
        let used = usage.and_then(|usage| usage.of(&category.id));
        Line {
            category: category.clone(),
            budgeted: expense.map(|figures| figures.budgeted),
            moved: if is_income {
                income.map(|figures| figures.received)
            } else {
                expense.map(|figures| -figures.spent)
            },
            balance: expense.map(|figures| figures.balance),
            history,
            month_count: used.map_or(0, |used| used.month_count),
            is_declared: used.is_some_and(|used| used.declared),
            is_edited: used.is_some_and(|used| used.diverged),
            rules: rules_into(rules, &category.id),
        }
    };
    let block = |group: &CategoryGroup| Block {
        group: group.clone(),
        is_declared: usage.is_some_and(|usage| usage.is_declared_group(&group.id)),
        is_edited: usage.is_some_and(|usage| usage.is_diverged_group(&group.id)),
        has_goal: month
            .and_then(|month| month.goal.as_ref())
            .is_some_and(|goal| goal.group_id == group.id),
        lines: group
            .categories
            .iter()
            .map(|category| line(category, group.is_income))
            .collect(),
    };
    let expense = groups.iter().filter(|group| !group.is_income);
    let income = groups.iter().filter(|group| group.is_income);
    expense.chain(income).map(block).collect()
}

/// What the list shows: hidden rows only when asked for, and with a search only the groups
/// and categories whose name has it. A group that matches by name keeps all its rows.
pub(crate) fn shown(blocks: &[Block], search: &str, show_hidden: bool) -> Vec<Block> {
    let needle = search.trim().to_lowercase();
    let has = |name: &str| name.to_lowercase().contains(&needle);
    let mut found = Vec::new();
    for block in blocks {
        if block.group.hidden && !show_hidden {
            continue;
        }
        let whole = needle.is_empty() || has(&block.group.name);
        let lines: Vec<Line> = block
            .lines
            .iter()
            .filter(|line| show_hidden || !line.category.hidden)
            .filter(|line| whole || has(&line.category.name))
            .cloned()
            .collect();
        if whole || !lines.is_empty() {
            found.push(Block {
                lines,
                ..block.clone()
            });
        }
    }
    found
}

/// How many groups and categories "Show hidden" would add.
pub(crate) fn hidden_count(blocks: &[Block]) -> usize {
    let lines = blocks.iter().flat_map(|block| &block.lines);
    let groups = blocks.iter().filter(|block| block.group.hidden).count();
    groups + lines.filter(|line| line.category.hidden).count()
}
