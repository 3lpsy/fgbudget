use fgbudget_actual_math::Month;
use fgbudget_orm::declared_row;

use super::record::Outcome;
use super::resolve::Resolver;
use super::state::State;
use super::{accounts, amounts, categories, groups};
use crate::DeclaredBudget;

/// What brings a budget's rows to its declaration, from what the budget holds now and the
/// records of its keys: a declared value is applied when it is not the one applied last, so
/// what a person changed since stays. Reads nothing and writes nothing.
pub(crate) fn plan_budget(
    budget: &DeclaredBudget,
    file_id: &str,
    state: &State,
    recorded: &[declared_row::Model],
    month: Month,
) -> Outcome {
    let declaration = &budget.declaration;
    let mut resolver = Resolver::new(file_id, recorded, declaration);
    let mut out = Outcome::default();
    accounts::plan(declaration, state, &mut resolver, &mut out);
    let groups = groups::plan(declaration, state, &mut resolver, &mut out);
    let rows = categories::plan(declaration, state, &groups, &mut resolver, &mut out);
    amounts::plan(budget, state, &rows, month, &mut out.actions);
    out
}
