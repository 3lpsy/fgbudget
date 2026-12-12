use std::collections::HashMap;

use fgbudget_actual_math::Month;

use super::action::Action;
use super::state::State;
use crate::DeclaredBudget;

/// Amounts, for `month` only: set where the budgeted amount is zero or unset. One a person
/// changed to something else is left alone unless the declaration enforces its amounts, and
/// a key without a row, as one a person deleted, gets none.
pub(super) fn plan(
    budget: &DeclaredBudget,
    state: &State,
    categories: &HashMap<String, String>,
    month: Month,
    actions: &mut Vec<Action>,
) {
    let declaration = &budget.declaration;
    let declared = declaration
        .category_groups
        .iter()
        .flat_map(|g| &g.categories);
    for category in declared {
        let (Some(amount), Some(id)) = (
            budget.amounts.get(&category.key),
            categories.get(&category.key),
        ) else {
            continue;
        };
        let current = state.amounts.get(id).copied().unwrap_or_default();
        if current != amount.0 && (current == 0 || declaration.enforce_amounts) {
            actions.push(Action::SetAmount {
                key: category.key.clone(),
                id: id.clone(),
                month,
                amount: *amount,
            });
        }
    }
}
