//! What is wrong with a rule, said where rules are listed and refused where one is written:
//! a category that is gone, and another rule with the same conditions that sets a different one.

use std::collections::HashMap;

use fgbudget_handlers::lookup::Lookup;
use fgbudget_rules::RuleSpec;
use fgbudget_wire::{ActionData, ActionField, ConditionData, RuleMatch, RuleStoreData};
use fgbudget_wire_meta::ApiError;

use super::convert::{action_data, condition_data};
use super::data::stored_match;

/// Said of a rule whose category was deleted with nothing to take its place.
pub(crate) const GONE: &str = "Its category no longer exists, so it sets none.";
/// What stands for a deleted category's name in a rule's sentence.
pub(crate) const DELETED: &str = "a deleted category";

/// Whether an action sets a category the budget no longer has.
pub(crate) fn is_gone(action: &ActionData, lookup: &Lookup) -> bool {
    action.field == ActionField::Category && lookup.category_name(&action.value).is_none()
}

/// What a rule matches, whatever the order of its conditions: two rules with one key match
/// the same transactions. One condition matches the same under "all" and "any".
pub(crate) fn key(r#match: RuleMatch, conditions: &[ConditionData]) -> String {
    let said = |one: &ConditionData| {
        let upper = one.value_to.as_deref().unwrap_or_default();
        let value = one.value.to_lowercase();
        format!("{:?} {:?} {value} {upper}", one.field, one.op)
    };
    let mut said: Vec<String> = conditions.iter().map(said).collect();
    said.sort();
    let joined = match (r#match, said.len()) {
        (RuleMatch::Any, 2..) => "any",
        _ => "all",
    };
    format!("{joined}: {}", said.join(" | "))
}

/// The category the last of some actions sets, if any does.
fn category_of<'a>(actions: impl Iterator<Item = &'a ActionData>) -> Option<&'a str> {
    let sets = actions.filter(|action| action.field == ActionField::Category);
    sets.last().map(|action| action.value.as_str())
}

/// A stored rule's key and the category it sets, when it sets one and every one of its
/// conditions is one this API reads.
fn keyed(spec: &RuleSpec) -> Option<(String, String)> {
    let conditions: Option<Vec<ConditionData>> =
        spec.conditions.iter().map(condition_data).collect();
    let conditions = conditions.filter(|found| !found.is_empty())?;
    let actions: Vec<ActionData> = spec.actions.iter().filter_map(action_data).collect();
    let category = category_of(actions.iter())?.to_owned();
    Some((key(stored_match(spec), &conditions), category))
}

/// Where a rule runs among rules that match the same: a later stage, then a later id, runs
/// later, and what runs last is what stays set.
fn order(spec: &RuleSpec) -> (u8, Vec<u16>) {
    let stage = match spec.stage.as_deref() {
        Some("pre") => 0,
        Some("post") => 2,
        _ => 1,
    };
    (stage, spec.id.encode_utf16().collect())
}

/// What to say of each rule that shares its conditions with a rule setting another
/// category, by rule id: which of them runs last and so decides.
pub(crate) fn conflicts(specs: &[(RuleSpec, bool)], lookup: &Lookup) -> HashMap<String, String> {
    let mut groups: HashMap<String, Vec<(&RuleSpec, String)>> = HashMap::new();
    for (spec, readable) in specs {
        if let (true, Some((key, category))) = (*readable, keyed(spec)) {
            groups.entry(key).or_default().push((spec, category));
        }
    }
    let mut said = HashMap::new();
    for mut group in groups.into_values() {
        if group.iter().all(|(_, category)| *category == group[0].1) {
            continue;
        }
        group.sort_by_key(|(spec, _)| order(spec));
        let Some((winner, won)) = group
            .last()
            .map(|(spec, won)| (spec.id.clone(), won.clone()))
        else {
            continue;
        };
        let name = lookup.category_name(&won);
        let name = name.unwrap_or_else(|| DELETED.to_owned());
        for (spec, _) in &group {
            let words = if spec.id == winner {
                "Another rule has the same conditions and sets a different category. This one \
                 runs last, so its category is the one set."
                    .to_owned()
            } else {
                format!(
                    "A rule with the same conditions runs later and sets {name}, so this one's \
                     category is not kept."
                )
            };
            said.insert(spec.id.clone(), words);
        }
    }
    said
}

/// Refuses a rule that sets a category the budget does not have.
pub(crate) fn ensure_category(data: &RuleStoreData, lookup: &Lookup) -> Result<(), ApiError> {
    if data.actions.iter().any(|action| is_gone(action, lookup)) {
        return Err(ApiError::not_found("Category not found"));
    }
    Ok(())
}

/// Refuses writing rule `id` into the conditions of another rule that sets a different
/// category: which of the two would decide is not something a person sees.
pub(crate) fn ensure_no_conflict(
    id: &str,
    data: &RuleStoreData,
    specs: &[(RuleSpec, bool)],
    lookup: &Lookup,
) -> Result<(), ApiError> {
    let Some(category) = category_of(data.actions.iter()) else {
        return Ok(());
    };
    let own = key(data.r#match, &data.conditions);
    let others = specs
        .iter()
        .filter(|(spec, readable)| *readable && spec.id != id);
    let mut others = others.filter_map(|(spec, _)| keyed(spec));
    let Some((_, sets)) = others.find(|(theirs, sets)| *theirs == own && sets != category) else {
        return Ok(());
    };
    let name = lookup.category_name(&sets);
    let name = name.unwrap_or_else(|| DELETED.to_owned());
    Err(ApiError::conflict(format!(
        "Another rule has the same conditions and sets {name}. Change that rule or delete it \
         first"
    )))
}
