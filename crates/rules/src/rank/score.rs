use std::cmp::Ordering;

use crate::compile::{ConditionOp, Rule};

fn op_score(op: ConditionOp) -> Option<u32> {
    use ConditionOp::*;
    Some(match op {
        Is | IsNot => 10,
        OneOf | NotOneOf => 9,
        IsApprox | IsBetween => 5,
        Gt | Gte | Lt | Lte => 1,
        Contains | DoesNotContain | Matches | HasTags | HasAnyTag | OnBudget | OffBudget => 0,
        And => return None,
    })
}

/// Upstream's `computeScore`: how specific a rule's conditions are. Lower runs first.
pub fn score(rule: &Rule) -> u32 {
    let conditions = rule.conditions();
    // An operator without a score resets the sum instead of adding to it.
    let sum = conditions
        .iter()
        .fold(0, |sum, c| op_score(c.op).map_or(0, |s| sum + s));
    let exact = conditions.iter().all(|c| {
        matches!(
            c.op,
            ConditionOp::Is
                | ConditionOp::IsNot
                | ConditionOp::IsApprox
                | ConditionOp::OneOf
                | ConditionOp::NotOneOf
        )
    });
    if exact { sum * 2 } else { sum }
}

// JavaScript compares strings by UTF-16 code unit.
fn id_order(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Upstream's `rankRules`: by stage, then by score, then by id. The sort is stable.
pub fn rank<'a>(rules: impl IntoIterator<Item = &'a Rule>) -> Vec<&'a Rule> {
    let mut ranked: Vec<(u32, &Rule)> = rules.into_iter().map(|r| (score(r), r)).collect();
    ranked.sort_by(|(score_a, a), (score_b, b)| {
        a.stage
            .cmp(&b.stage)
            .then(score_a.cmp(score_b))
            .then_with(|| id_order(&a.id, &b.id))
    });
    ranked.into_iter().map(|(_, rule)| rule).collect()
}
