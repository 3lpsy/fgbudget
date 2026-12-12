use fgbudget_actual_schedules::{Amount, Terms, When};
use fgbudget_rules::{ActionKind, Mappings, Rule, Slot, Transaction};

use super::load::Loaded;

pub(super) struct Candidate {
    id: String,
    amount: Amount,
    rule: Rule,
}

/// Compile one alternative for each active schedule. All its other conditions still apply.
pub(super) fn match_rules(loaded: &Loaded, mappings: &Mappings) -> Vec<Candidate> {
    loaded
        .schedules
        .iter()
        .filter(|schedule| !schedule.is_completed && !loaded.inactive.contains(&schedule.id))
        .filter_map(|schedule| {
            let row = loaded.rules.iter().find(|row| row.id == schedule.rule_id)?;
            if row.conditions_op.as_deref() != Some("and") {
                return None;
            }
            let original = row.conditions.as_deref()?;
            let mut terms = Terms::read(original).ok()?;
            terms.payee.as_ref()?;
            if !matches!(terms.when, Some(When::Recurs(_))) {
                return None;
            }
            let amount = terms.amount?;
            // A deliberate amount predicate is strict. Price-change detection belongs to legacy recurring items.
            let raw: Vec<serde_json::Value> = serde_json::from_str(original).ok()?;
            if loaded.any_date.contains(&schedule.id)
                || raw
                    .iter()
                    .any(|c| fgbudget_rules::ScheduledDate::of(c).is_some())
            {
                return None;
            }
            terms.account.as_ref()?;
            terms.amount = None;
            let mut row = row.clone();
            row.conditions = Some(terms.write_edits(original).ok()?);
            let rule = Rule::from_row(&row, mappings);
            let mut links = rule
                .actions()
                .iter()
                .filter_map(|action| match &action.kind {
                    ActionKind::LinkSchedule { value } if action.split_index == 0 => value.as_str(),
                    _ => None,
                });
            if links.next() != Some(schedule.id.as_str()) || links.next().is_some() {
                return None;
            }
            Some(Candidate {
                id: schedule.id.clone(),
                amount,
                rule,
            })
        })
        .collect()
}

/// The native match wins. Neither a date exception nor a changed price can resolve an overlap.
pub(super) fn assign(tx: &mut Transaction, rules: &[Candidate], offbudget: Option<bool>) {
    if !tx.schedule.is_absent() {
        return;
    }
    let Some(amount) = tx.amount.value().copied() else {
        return;
    };
    let mut matches = rules.iter().filter(|candidate| {
        let (low, high) = candidate.amount.range();
        let eligible = low.signum() == amount.signum() && high.signum() == amount.signum();
        eligible && candidate.rule.is_match(tx, offbudget)
    });
    let Some(candidate) = matches.next() else {
        return;
    };
    if matches.next().is_none() && !candidate.amount.is_match(amount) {
        tx.schedule = Slot::Value(candidate.id.clone());
    }
}
