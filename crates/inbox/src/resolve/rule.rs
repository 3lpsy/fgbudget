use fgbudget_actual_queries::{StoredRule, Transaction, rules};
use fgbudget_changes::{RuleRow, create_rule, new_id, update_rule};
use fgbudget_rules::{Field, Item, PlainAction, PlainCondition, PlainOp, RuleSpec};
use fgbudget_sync_core::Change;
use sea_orm::ConnectionTrait;
use serde_json::{Value, json};

use crate::InboxError;

/// A rule an "always" answer moved to its category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedRule {
    pub id: String,
    /// The category the rule set before.
    pub category_id: String,
}

/// What "always" answers did to the rules: the ones made, by id, and the ones moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleChanges {
    pub made: Vec<String>,
    pub moved: Vec<MovedRule>,
}

/// The condition "always" keys its rule on: this payee, or without one this bank text.
fn key_of(about: &Transaction) -> Option<PlainCondition> {
    let (field, value) = match (&about.payee, &about.imported_payee) {
        (Some(payee), _) => (Field::Payee, payee),
        (None, Some(text)) if !text.trim().is_empty() => (Field::ImportedPayee, text),
        _ => return None,
    };
    let (op, value) = (PlainOp::Is, value.clone());
    Some(PlainCondition {
        field,
        op,
        value,
        value_to: None,
    })
}

/// What the rule "always" makes is keyed by, so one answer makes one rule per payee.
pub(crate) fn rule_key(about: &Transaction) -> Option<String> {
    let key = key_of(about)?;
    let kind = if key.field == Field::Payee { "p" } else { "t" };
    Some(format!("{kind}:{}", key.value))
}

/// The rule "always" makes, in upstream's stored form.
fn made_row(key: &PlainCondition, category: &str) -> RuleRow {
    let (field, kind) = match key.field {
        Field::Payee => ("description", "id"),
        _ => ("imported_description", "string"),
    };
    let condition = json!({"op": "is", "field": field, "value": key.value, "type": kind});
    let action = json!({"op": "set", "field": "category", "value": category, "type": "id"});
    RuleRow {
        stage: None,
        conditions_op: "and".to_owned(),
        conditions: json!([condition]).to_string(),
        actions: json!([action]).to_string(),
    }
}

/// The category a rule sets when its one listed condition is `key`. Listed is what the rules
/// API shows, so this reads the rules as the card and the sheet did before they asked.
fn deciding(spec: &RuleSpec, key: &PlainCondition) -> Option<String> {
    let mut listed = spec.conditions.iter().filter_map(PlainCondition::read);
    let (Some(only), None) = (listed.next(), listed.next()) else {
        return None;
    };
    let mut actions = spec.actions.iter().filter_map(PlainAction::read);
    let action = actions.find(|action| action.field == Field::Category)?;
    (only == *key).then_some(action.value)
}

fn spec_of(row: StoredRule) -> Option<RuleSpec> {
    let row = fgbudget_rules::RuleRow {
        id: row.id,
        stage: row.stage,
        conditions_op: row.conditions_op,
        conditions: row.conditions,
        actions: row.actions,
        tombstone: false,
    };
    RuleSpec::parse(&row).ok()
}

/// The rule with each category it sets changed to `category`, everything else as stored.
fn moved_row(spec: &RuleSpec, category: &str) -> Result<RuleRow, InboxError> {
    let unwritable = |_| InboxError::Invalid("a rule could not be written");
    let mut moved = spec.clone();
    for item in &mut moved.actions {
        if PlainAction::read(item).is_some_and(|action| action.field == Field::Category) {
            let mut json = item.json().clone();
            json["value"] = Value::String(category.to_owned());
            *item = Item::new(json).map_err(unwritable)?;
        }
    }
    let row = moved.to_row().map_err(unwritable)?;
    Ok(RuleRow {
        stage: row.stage,
        conditions_op: row.conditions_op.unwrap_or_else(|| "and".to_owned()),
        conditions: row.conditions.unwrap_or_else(|| "[]".to_owned()),
        actions: row.actions.unwrap_or_else(|| "[]".to_owned()),
    })
}

/// The changes that give the payee `category` from now on, and what they do. A rule that
/// already files it so leaves nothing to do; editable ones filing it elsewhere are moved, never
/// joined by another; filed elsewhere only by rules another app edits, no rule goes beside them.
pub(crate) async fn always_rule<C: ConnectionTrait>(
    db: &C,
    about: &Transaction,
    category: &str,
) -> Result<(Vec<Change>, RuleChanges), InboxError> {
    let Some(key) = key_of(about) else {
        return Ok((Vec::new(), RuleChanges::default()));
    };
    let specs: Vec<RuleSpec> = rules(db).await?.into_iter().filter_map(spec_of).collect();
    let found: Vec<(&RuleSpec, String)> = specs
        .iter()
        .filter_map(|spec| Some((spec, deciding(spec, &key)?)))
        .collect();
    // A rule only another app can edit may hold conditions the list leaves out, so it never
    // proves the payee filed.
    if found
        .iter()
        .any(|(spec, set)| spec.is_plain() && set == category)
    {
        return Ok((Vec::new(), RuleChanges::default()));
    }
    let elsewhere: Vec<&(&RuleSpec, String)> =
        found.iter().filter(|(_, set)| set != category).collect();
    let (mut changes, mut done) = (Vec::new(), RuleChanges::default());
    for (spec, before) in elsewhere.iter().filter(|(spec, _)| spec.is_plain()) {
        changes.extend(update_rule(db, &spec.id, &moved_row(spec, category)?).await?);
        let (id, category_id) = (spec.id.clone(), before.clone());
        done.moved.push(MovedRule { id, category_id });
    }
    if elsewhere.is_empty() {
        let id = new_id();
        changes.extend(create_rule(&id, &made_row(&key, category))?);
        done.made.push(id);
    }
    Ok((changes, done))
}
