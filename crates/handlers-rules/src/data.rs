use fgbudget_actual_queries::{StoredRule, rules};
use fgbudget_config::Locale;
use fgbudget_handlers::errors::read_error;
use fgbudget_handlers::lookup::Lookup;
use fgbudget_orm::DbConnection;
use fgbudget_rules::{RuleRow, RuleSpec};
use fgbudget_wire::{
    ActionData, ActionField, ConditionData, ConditionField, ConditionOp, RuleData, RuleMatch,
};
use fgbudget_wire_meta::ApiError;
use std::collections::HashMap;

use super::convert::{action_data, condition_data, resolved_action};
use super::words::{OTHER_ACTION, OTHER_CONDITION, action_words, condition_words};

pub(super) const OR: &str = "or";
pub(super) const AND: &str = "and";

/// The live rules as stored, parsed. A row whose JSON cannot be read keeps its id and nothing
/// else, so it is listed and can be deleted.
pub async fn stored_rules(live: &DbConnection) -> Result<Vec<(RuleSpec, bool)>, ApiError> {
    Ok(parsed(rules(live).await.map_err(read_error)?))
}

/// Rule rows parsed, each with whether its JSON could be read.
pub(crate) fn parsed(rows: Vec<StoredRule>) -> Vec<(RuleSpec, bool)> {
    let specs = rows.into_iter().map(|row| {
        let row = RuleRow {
            id: row.id,
            stage: row.stage,
            conditions_op: row.conditions_op,
            conditions: row.conditions,
            actions: row.actions,
            tombstone: false,
        };
        match RuleSpec::parse(&row) {
            Ok(spec) => (spec, true),
            Err(_) => {
                let id = row.id;
                (
                    RuleSpec {
                        id,
                        ..RuleSpec::default()
                    },
                    false,
                )
            }
        }
    });
    specs.collect()
}

pub(crate) fn stored_match(spec: &RuleSpec) -> RuleMatch {
    if spec.conditions_op.as_deref() == Some(OR) {
        RuleMatch::Any
    } else {
        RuleMatch::All
    }
}

pub fn listed_rule(
    spec: &RuleSpec,
    readable: bool,
    lookup: &Lookup,
    locale: &Locale,
    schedules: &super::schedules::Schedules,
) -> RuleData {
    worded_rule(
        spec,
        readable,
        lookup,
        locale,
        schedules,
        schedules.owners.get(&spec.id),
    )
}

pub(super) fn worded_rule(
    spec: &RuleSpec,
    readable: bool,
    lookup: &Lookup,
    locale: &Locale,
    schedules: &super::schedules::Schedules,
    owner: Option<&super::schedules::Schedule>,
) -> RuleData {
    let conditions: Vec<Option<ConditionData>> = spec
        .conditions
        .iter()
        .map(|i| condition_data(i).or_else(|| super::schedules::date_data(i, owner)))
        .collect();
    let actions: Vec<Option<ActionData>> = spec
        .actions
        .iter()
        .map(|item| {
            resolved_action(item, lookup).or_else(|| super::schedules::link_data(item, owner))
        })
        .collect();
    let r#match = stored_match(spec);
    let joiner = if r#match == RuleMatch::Any {
        " or "
    } else {
        " and "
    };
    let summary = conditions.iter().map(|condition| match condition {
        Some(condition) => condition_words(condition, lookup, locale),
        None => OTHER_CONDITION.to_owned(),
    });
    let outcome = actions.iter().map(|action| {
        action
            .as_ref()
            .map(|a| action_words(a, lookup, schedules))
            .unwrap_or_else(|| OTHER_ACTION.into())
    });
    let (summary, outcome): (Vec<String>, Vec<String>) = (summary.collect(), outcome.collect());
    let links = actions
        .iter()
        .flatten()
        .filter(|a| a.field == ActionField::LinkRecurring)
        .count();
    let dates = conditions
        .iter()
        .flatten()
        .filter(|c| c.field == ConditionField::ScheduledDate)
        .count();
    let is_gone = |action: &ActionData| super::problems::is_gone(action, lookup);
    let problems = match actions.iter().flatten().any(is_gone) {
        true => vec![super::problems::GONE.to_owned()],
        false => Vec::new(),
    };
    let editable = readable
        && !conditions.is_empty()
        && !actions.is_empty()
        && conditions.iter().all(Option::is_some)
        && actions.iter().all(Option::is_some)
        && links <= 1
        && dates == links
        && (links == 0 || schedules.enabled)
        && (owner.is_none() || (links == 1 && dates == 1));
    RuleData {
        recurring_id: owner.map(|o| o.row.id.clone()),
        id: spec.id.clone(),
        r#match,
        conditions: conditions.into_iter().flatten().collect(),
        actions: actions.into_iter().flatten().collect(),
        summary: summary.join(joiner),
        outcome: outcome.join(", "),
        editable,
        problems,
    }
}

pub(super) fn internal<E: std::fmt::Display>(error: E) -> ApiError {
    tracing::error!(%error, "a rule could not be written");
    ApiError::panic("Internal server error")
}

/// The row the change builders take for a rule.
pub(crate) fn change_row(spec: &RuleSpec) -> Result<fgbudget_changes::RuleRow, ApiError> {
    let row = spec.to_row().map_err(internal)?;
    Ok(fgbudget_changes::RuleRow {
        stage: row.stage,
        conditions_op: row.conditions_op.unwrap_or_else(|| AND.to_owned()),
        conditions: row.conditions.unwrap_or_else(|| "[]".to_owned()),
        actions: row.actions.unwrap_or_else(|| "[]".to_owned()),
    })
}

/// Each listed rule with what is wrong among the rules as a whole added: `specs` are every
/// stored rule, of which `rules` may be one page.
pub(crate) fn with_conflicts(
    mut rules: Vec<RuleData>,
    specs: &[(RuleSpec, bool)],
    lookup: &Lookup,
) -> Vec<RuleData> {
    let mut said = super::problems::conflicts(specs, lookup);
    for rule in &mut rules {
        rule.problems.extend(said.remove(&rule.id));
    }
    rules
}

/// The category a rule always gives a payee, by payee id: a rule whose one condition is
/// "payee is" and that sets a category. Of several such rules the one that runs last decides,
/// as when they are applied: a later stage, then a later id.
pub fn payee_categories(specs: &[(RuleSpec, bool)]) -> HashMap<String, String> {
    let stage = |spec: &RuleSpec| match spec.stage.as_deref() {
        Some("pre") => 0,
        Some("post") => 2,
        _ => 1,
    };
    let mut ordered: Vec<&RuleSpec> = specs.iter().map(|(spec, _)| spec).collect();
    ordered.sort_by_key(|spec| (stage(spec), spec.id.encode_utf16().collect::<Vec<u16>>()));
    let mut found = HashMap::new();
    for spec in ordered {
        let [condition] = spec.conditions.as_slice() else {
            continue;
        };
        let Some(condition) = condition_data(condition) else {
            continue;
        };
        if condition.field != ConditionField::Payee || condition.op != ConditionOp::Is {
            continue;
        }
        let mut actions = spec.actions.iter().filter_map(action_data);
        if let Some(action) = actions.find(|action| action.field == ActionField::Category) {
            found.insert(condition.value, action.value);
        }
    }
    found
}
