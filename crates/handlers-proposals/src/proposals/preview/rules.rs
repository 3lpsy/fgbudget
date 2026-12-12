use fgbudget_changes::delete_rule;
use fgbudget_extractors::OpenBudget;
use fgbudget_handlers::AppState;
use fgbudget_handlers::errors::change_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers_rules::{Schedules, listed_rule, prepare, stored_rules};
use fgbudget_wire::{ProposalActionData, RuleData, RuleStoreData};
use fgbudget_wire_meta::ApiError;

use super::rows::{Preview, Rows, named_row};

/// A stored rule as the list shows it, with what a `PUT` of it as it is would send.
pub(crate) async fn stored_rule(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    id: &str,
) -> Result<(RuleData, Lookup), ApiError> {
    let locale = budget.locale().await?;
    let file = budget.file().id.clone();
    let live = budget.db().await?;
    let specs = stored_rules(live).await?;
    let found = specs.iter().find(|(spec, _)| spec.id == id);
    let (spec, readable) = found.ok_or_else(|| ApiError::not_found("Rule not found"))?;
    let lookup = Lookup::load(live).await?;
    let schedules = Schedules::load(state, &file, live).await?;
    Ok((
        listed_rule(spec, *readable, &lookup, &locale, &schedules),
        lookup,
    ))
}

pub(super) async fn create(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    data: &RuleStoreData,
) -> Result<Preview, ApiError> {
    let rule = prepare(state, budget, None, data).await?.after;
    let mut rows = Rows::default();
    let row = named_row("", &format!("When {}", rule.summary));
    rows.change(row, "New rule", (None, Some(rule.outcome)));
    rows.finish(action, "Add a rule".to_owned())
}

pub(super) async fn update(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    (id, data): (&str, &RuleStoreData),
) -> Result<Preview, ApiError> {
    let edit = prepare(state, budget, Some(id), data).await?;
    let old = edit
        .before
        .ok_or_else(|| ApiError::not_found("Rule not found"))?;
    let new = edit.after;
    let mut rows = Rows::default();
    let row = || named_row(id, &format!("When {}", old.summary));
    if old.summary != new.summary || old.r#match != new.r#match {
        let change = (Some(old.summary.clone()), Some(new.summary.clone()));
        rows.change(row(), "When", change);
    }
    if old.outcome != new.outcome {
        let change = (Some(old.outcome.clone()), Some(new.outcome.clone()));
        rows.change(row(), "Then", change);
    }
    rows.finish(action, "Change a rule".to_owned())
}

pub(super) async fn delete(
    state: &AppState,
    budget: &mut OpenBudget<'_>,
    action: &ProposalActionData,
    id: &str,
) -> Result<Preview, ApiError> {
    let (old, _) = stored_rule(state, budget, id).await?;
    // The builder refuses a rule a schedule runs on; nothing is written here.
    let planned = delete_rule(budget.db().await?, id).await;
    planned.map_err(change_error)?;
    let mut rows = Rows::default();
    let row = named_row(id, &format!("When {}", old.summary));
    rows.change(row, "Rule", (Some(old.outcome), None));
    rows.finish(action, "Delete a rule".to_owned())
}
