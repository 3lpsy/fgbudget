use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_wire::RuleData;
use fgbudget_wire_meta::{ApiError, ResponseData};

use super::data::{listed_rule, stored_rules, with_conflicts};

/// Every live rule with its two sentences, schedules' own rules included, by id.
pub async fn handle(
    state: &fgbudget_handlers::AppState,
    budget: &mut ReadBudget<'_>,
) -> Result<ResponseData<Vec<RuleData>>, ApiError> {
    let locale = budget.locale().await?;
    let file = budget.file().id.clone();
    let live = budget.db().await?;
    let specs = stored_rules(live).await?;
    let lookup = Lookup::load(live).await?;
    let schedules = super::schedules::Schedules::load(state, &file, live).await?;
    let rules = specs.iter();
    let rules = rules
        .map(|(spec, readable)| listed_rule(spec, *readable, &lookup, &locale, &schedules))
        .collect();
    Ok(ResponseData::from_data(with_conflicts(
        rules, &specs, &lookup,
    )))
}
