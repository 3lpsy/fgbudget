use std::collections::{HashMap, HashSet};

use crate::{BudgetInput, Category, Group, MathError, Month};

/// What one category has in one month; all zero when no row names it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Cell {
    pub budgeted: i64,
    pub carryover: bool,
    pub sum: i64,
}

pub(crate) struct PlanGroup<'a> {
    pub group: &'a Group,
    /// Indexes into `Plan::categories`, in display order.
    pub categories: Vec<usize>,
}

/// The input, validated and indexed for the month loop.
pub(crate) struct Plan<'a> {
    pub groups: Vec<PlanGroup<'a>>,
    pub categories: Vec<&'a Category>,
    /// The first income group: the client takes total income from it alone.
    pub income_group: usize,
    cells: HashMap<(Month, usize), Cell>,
    holds: HashMap<Month, i64>,
}

impl<'a> Plan<'a> {
    pub fn new(input: &'a BudgetInput) -> Result<Self, MathError> {
        let mut groups = Vec::with_capacity(input.groups.len());
        let mut group_index = HashMap::new();
        for group in &input.groups {
            if group_index
                .insert(group.id.as_str(), groups.len())
                .is_some()
            {
                return Err(MathError::DuplicateGroup {
                    id: group.id.clone(),
                });
            }
            groups.push(PlanGroup {
                group,
                categories: Vec::new(),
            });
        }
        let income_group = input
            .groups
            .iter()
            .position(|group| group.is_income)
            .ok_or(MathError::NoIncomeGroup)?;

        let mut categories = Vec::new();
        let mut category_index = HashMap::new();
        let mut seen = HashSet::new();
        for category in &input.categories {
            if !seen.insert(category.id.as_str()) {
                return Err(MathError::DuplicateCategory {
                    id: category.id.clone(),
                });
            }
            let Some(&group) = group_index.get(category.group.as_str()) else {
                continue;
            };
            if groups[group].group.is_income != category.is_income {
                return Err(MathError::KindMismatch {
                    id: category.id.clone(),
                });
            }
            category_index.insert(category.id.as_str(), categories.len());
            groups[group].categories.push(categories.len());
            categories.push(category);
        }

        let mut plan = Self {
            groups,
            categories,
            income_group,
            cells: HashMap::new(),
            holds: HashMap::new(),
        };
        plan.load_rows(input, &category_index)?;
        Ok(plan)
    }

    // Duplicates are refused over every row, relevant or not, so the answer never depends on row order.
    fn load_rows(
        &mut self,
        input: &'a BudgetInput,
        index: &HashMap<&str, usize>,
    ) -> Result<(), MathError> {
        let is_in_range = |month: Month| (input.first_month..=input.last_month).contains(&month);

        let mut seen = HashSet::new();
        for row in &input.budgets {
            if !seen.insert((row.month, row.category.as_str())) {
                return Err(MathError::DuplicateBudgetRow {
                    month: row.month,
                    category: row.category.clone(),
                });
            }
            if let Some(&category) = index
                .get(row.category.as_str())
                .filter(|_| is_in_range(row.month))
            {
                let cell = self.cells.entry((row.month, category)).or_default();
                cell.budgeted = row.amount;
                cell.carryover = row.carryover;
            }
        }
        seen.clear();
        for row in &input.sums {
            if !seen.insert((row.month, row.category.as_str())) {
                return Err(MathError::DuplicateSumRow {
                    month: row.month,
                    category: row.category.clone(),
                });
            }
            if let Some(&category) = index
                .get(row.category.as_str())
                .filter(|_| is_in_range(row.month))
            {
                self.cells.entry((row.month, category)).or_default().sum = row.amount;
            }
        }
        for row in &input.holds {
            if self.holds.insert(row.month, row.buffered).is_some() {
                return Err(MathError::DuplicateHoldRow { month: row.month });
            }
        }
        Ok(())
    }

    pub fn cell(&self, month: Month, category: usize) -> Cell {
        self.cells
            .get(&(month, category))
            .copied()
            .unwrap_or_default()
    }

    /// The amount held by hand in `month`, 0 without a row.
    pub fn hold(&self, month: Month) -> i64 {
        self.holds.get(&month).copied().unwrap_or(0)
    }
}
