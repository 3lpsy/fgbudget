use crate::compile::{ConditionOp, Rule, Test};
use crate::model::Field;
use crate::{Slot, Transaction};

// The key of rules that are tried for every transaction.
const ANY: &str = "*";

/// Upstream's `RuleIndexer.getKey`: the whole value lower-cased, or its first UTF-16 unit.
fn key(value: &str, first_char: bool) -> String {
    if value.is_empty() {
        return ANY.to_owned();
    }
    if !first_char {
        return value.to_lowercase();
    }
    match value.chars().next().filter(|c| c.len_utf16() == 1) {
        Some(c) => c.to_lowercase().collect(),
        // Half of a surrogate pair has no lower case, so it keys by its code unit.
        None => format!("\\u{:04x}", value.encode_utf16().next().unwrap_or_default()),
    }
}

/// The keys a rule is indexed under for `field`: those of its first condition on that field
/// when it is an equality, else `*`.
fn rule_keys(rule: &Rule, field: Field, first_char: bool) -> Vec<String> {
    let condition = rule.conditions().iter().find(|c| c.field == field);
    match condition.map(|c| (c.op, &c.test)) {
        Some((ConditionOp::Is | ConditionOp::IsNot, Test::Is { operand, .. })) => {
            vec![key(operand.as_deref().unwrap_or_default(), first_char)]
        }
        Some((ConditionOp::OneOf | ConditionOp::NotOneOf, Test::OneOf { values, other, .. })) => {
            // An element that is not a string has no key and lands under `*`.
            let keys = values.iter().map(|value| key(value, first_char));
            keys.chain(other.then(|| ANY.to_owned())).collect()
        }
        _ => vec![ANY.to_owned()],
    }
}

fn is_applicable(rule: &Rule, field: Field, first_char: bool, slot: &Slot<String>) -> bool {
    let wanted = slot.truthy().map(|value| key(value, first_char));
    rule_keys(rule, field, first_char)
        .iter()
        .any(|k| k == ANY || wanted.as_deref() == Some(k.as_str()))
}

/// Whether upstream's two indexes hand the rule to `runRules` for this transaction: by the
/// first character of its imported payee, or by its payee. A rule neither index offers never
/// runs, even where its conditions would hold.
pub(crate) fn is_candidate(rule: &Rule, original: &Transaction) -> bool {
    rule.is_valid()
        && (is_applicable(rule, Field::ImportedPayee, true, &original.imported_payee)
            || is_applicable(rule, Field::Payee, false, &original.payee))
}
