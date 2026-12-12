use super::outcome::{Outcome, Skipped};
use super::split::exec_split;
use crate::compile::{Action, ConditionsOp, Mappings, Rule};
use crate::error::ApplyError;
use crate::model::RuleRow;
use crate::rank::{is_candidate, rank};
use crate::{Slot, Transaction, World};

/// The rules of one budget file.
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    rules: Vec<Rule>,
    schedule_links: super::ScheduleLinks,
}

impl Rule {
    /// Upstream's `evalConditions`: a rule without conditions matches nothing.
    pub fn is_match(&self, transaction: &Transaction, offbudget: Option<bool>) -> bool {
        let mut conditions = self.conditions().iter();
        let holds = |c: &crate::Condition| c.is_match(transaction, offbudget);
        match self.conditions_op {
            _ if self.conditions().is_empty() => false,
            ConditionsOp::Or => conditions.any(holds),
            ConditionsOp::And => conditions.all(holds),
        }
    }
}

/// Upstream's `execActions`: the actions without a split index, then the splits.
fn exec_actions(
    actions: &[Action],
    mut t: Transaction,
    world: &mut World,
    rule_id: &str,
    skipped: &mut Vec<Skipped>,
) -> Result<Transaction, ApplyError> {
    let (mut split, mut deepest) = (Vec::new(), 0);
    for (position, action) in actions.iter().enumerate() {
        deepest = deepest.max(action.split_index);
        if action.split_index > 0 {
            split.push((position, action));
        } else if let Err(reason) = action.exec(&mut t, world) {
            skipped.push(Skipped {
                rule_id: rule_id.to_owned(),
                action: position,
                reason,
            });
        }
    }
    // A split of a split is not made: the rule stops at its own fields.
    if split.is_empty() || t.is_child {
        return Ok(t);
    }
    exec_split(&split, t, world, rule_id, skipped).ok_or(ApplyError::SplitIndexGap {
        rule_id: rule_id.to_owned(),
        split_index: deepest,
    })
}

/// Upstream's `resolvePayeeNameForRules`: a payee a rule named becomes a payee id.
fn resolve_payee_name(t: &mut Transaction, world: &mut World) {
    if t.payee_name.is_absent() || t.payee.value().map(String::as_str) != Some("new") {
        return;
    }
    t.payee = match t.payee_name.truthy() {
        Some(name) => Slot::Value(world.payee_for_name(name)),
        None => Slot::Null,
    };
}

fn category_group(t: &Transaction, world: &World) -> Slot<String> {
    let group = t
        .category
        .truthy()
        .and_then(|id| world.category_groups.get(id));
    group.map_or(Slot::Absent, |group| group.clone().into())
}

/// Upstream's `prepareTransactionForRules`, less the running balance.
fn prepare(t: &mut Transaction, world: &World) -> Option<bool> {
    if let Some(name) = t.payee.truthy().and_then(|id| world.payee_names.get(id)) {
        t.payee_name = Slot::Value(name.clone());
    }
    let group = category_group(t, world);
    if !group.is_absent() {
        t.category_group = group;
    }
    t.account
        .truthy()
        .and_then(|id| world.accounts_offbudget.get(id))
        .copied()
}

fn finalize(t: &mut Transaction, world: &mut World) {
    resolve_payee_name(t, world);
    t.payee_name = Slot::Absent;
    t.category_group = Slot::Absent;
}

impl RuleSet {
    /// Upstream's `loadRules`: rows that are deleted or lack either column are left out.
    pub fn from_rows<'a>(rows: impl IntoIterator<Item = &'a RuleRow>, mappings: &Mappings) -> Self {
        let live =
            |row: &&RuleRow| !row.tombstone && row.conditions.is_some() && row.actions.is_some();
        Self {
            schedule_links: Default::default(),
            rules: rows
                .into_iter()
                .filter(live)
                .map(|row| Rule::from_row(row, mappings))
                .collect(),
        }
    }

    pub fn with_schedule_links(mut self, links: super::ScheduleLinks) -> Self {
        self.schedule_links = links;
        self
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// Every valid rule in the order upstream would run them.
    pub fn ranked(&self) -> Vec<&Rule> {
        rank(self.rules.iter().filter(|rule| rule.is_valid()))
    }

    /// Upstream's `runRules`: what import, bank sync and manual entry run on a transaction.
    pub fn run(&self, transaction: &Transaction, world: &mut World) -> Result<Outcome, ApplyError> {
        let candidates = rank(
            self.rules
                .iter()
                .filter(|rule| is_candidate(rule, transaction)),
        );
        let mut t = transaction.clone();
        let offbudget = prepare(&mut t, world);
        let mut last_category = t.category.value().cloned();
        // A transaction a schedule posted runs that schedule's rule whatever its conditions
        // say, and no other schedule's rule.
        let own = t
            .schedule
            .value()
            .and_then(|id| world.schedule_rules.get(id))
            .cloned();
        let own = own.unwrap_or_default();
        let others: Vec<String> = world
            .other_schedule_rules(&own)
            .into_iter()
            .map(str::to_owned)
            .collect();
        let (mut applied, mut skipped) = (Vec::new(), Vec::new());

        for &rule in &candidates {
            let forced = !own.is_empty() && rule.id == own;
            if !own.is_empty() && !forced && others.contains(&rule.id) {
                continue;
            }
            if forced
                || self
                    .schedule_links
                    .is_match(rule, &candidates, &t, offbudget, transaction)
            {
                t = exec_actions(rule.actions(), t, world, &rule.id, &mut skipped)?;
                applied.push(rule.id.clone());
            }
            resolve_payee_name(&mut t, world);
            // A later rule's `category_group` condition must see the group of the category
            // an earlier rule set.
            if t.category.value() != last_category.as_ref() {
                last_category = t.category.value().cloned();
                t.category_group = category_group(&t, world);
            }
        }
        finalize(&mut t, world);
        Ok(Outcome {
            transaction: t,
            applied,
            skipped,
        })
    }
}

/// Upstream's `applyActions`: actions applied by hand to one transaction, with no conditions.
/// The transaction and each split are finished separately, as upstream does.
pub fn apply_actions(
    actions: &[Action],
    transaction: &Transaction,
    world: &mut World,
) -> Result<Outcome, ApplyError> {
    let mut t = transaction.clone();
    prepare(&mut t, world);
    let mut skipped = Vec::new();
    t = exec_actions(actions, t, world, "", &mut skipped)?;
    finalize(&mut t, world);
    for child in &mut t.subtransactions {
        finalize(child, world);
    }
    Ok(Outcome {
        transaction: t,
        applied: Vec::new(),
        skipped,
    })
}
