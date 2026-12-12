use fgbudget_actual_queries::rule_page;
use fgbudget_extractors::ReadBudget;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_handlers::paging::Paging;
use fgbudget_wire::{RuleData, SearchPageQuery};
use fgbudget_wire_meta::{ApiError, Cursor, CursorPage, PageLimits, ResponseData};

use super::data::{listed_rule, parsed, stored_rules, with_conflicts};

fn is_said(rule: &RuleData, needle: &str) -> bool {
    rule.summary.to_lowercase().contains(needle) || rule.outcome.to_lowercase().contains(needle)
}

/// One page of the live rules by id, each with its two sentences. A search looks in the
/// sentences, which only exist once a rule is worded: every rule is then read and worded
/// once for the request, bounded by how many rules the budget has.
pub async fn handle(
    state: &fgbudget_handlers::AppState,
    budget: &mut ReadBudget<'_>,
    pages: &PageLimits,
    query: SearchPageQuery,
) -> Result<ResponseData<CursorPage<RuleData>>, ApiError> {
    let paging = Paging::of(pages, query.size, query.after.as_deref())?;
    let after = paging.after.as_ref().map(|cursor| cursor.id.as_str());
    let locale = budget.locale().await?;
    let file = budget.file().id.clone();
    let live = budget.db().await?;
    let lookup = Lookup::load(live).await?;
    let schedules = super::schedules::Schedules::load(state, &file, live).await?;
    let cursor = |rule: &RuleData| Cursor::of_id(&rule.id);
    let Some(search) = query.wanted() else {
        let rows = rule_page(live, after, paging.size).await;
        let specs = parsed(rows.map_err(read_error)?);
        let worded = specs.iter();
        let rules: Vec<RuleData> = worded
            .map(|(spec, readable)| listed_rule(spec, *readable, &lookup, &locale, &schedules))
            .collect();
        // A conflict is between a rule and any other, on this page or not.
        let rules = with_conflicts(rules, &stored_rules(live).await?, &lookup);
        let page = CursorPage::cut(rules, paging.size, cursor, |rule| rule);
        return Ok(ResponseData::from_data(page));
    };
    let needle = search.to_lowercase();
    let specs = stored_rules(live).await?;
    let later = specs
        .iter()
        .filter(|(spec, _)| after.is_none_or(|after| spec.id.as_str() > after));
    let worded =
        later.map(|(spec, readable)| listed_rule(spec, *readable, &lookup, &locale, &schedules));
    let limit = usize::try_from(paging.size).unwrap_or(usize::MAX);
    let rules: Vec<RuleData> = worded
        .filter(|rule| is_said(rule, &needle))
        .take(limit.saturating_add(1))
        .collect();
    let rules = with_conflicts(rules, &specs, &lookup);
    Ok(ResponseData::from_data(CursorPage::cut(
        rules,
        paging.size,
        cursor,
        |rule| rule,
    )))
}
