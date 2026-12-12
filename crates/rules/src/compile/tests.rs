use serde_json::{Value, json};

use super::{Mappings, PATTERN_MAX_BYTES, Rule};
use crate::model::RuleRow;
use crate::{Slot, Transaction};

fn rule(conditions: Value) -> Rule {
    let row = RuleRow {
        id: "r".to_owned(),
        conditions: Some(conditions.to_string()),
        actions: Some("[]".to_owned()),
        ..RuleRow::default()
    };
    Rule::from_row(&row, &Mappings::new())
}

fn notes(text: &str) -> Transaction {
    Transaction {
        notes: Slot::Value(text.to_owned()),
        ..Transaction::default()
    }
}

fn matches(pattern: &str, text: &str) -> bool {
    rule(json!([{"op": "matches", "field": "notes", "value": pattern}]))
        .is_match(&notes(text), None)
}

#[test]
fn a_backtracking_bomb_finishes_and_answers() {
    // Exponential for a backtracking engine; linear here.
    assert!(!matches("^(a+)+$", &format!("{}!", "a".repeat(5000))));
    assert!(matches("^(a|aa)+$", &"a".repeat(5000)));
}

#[test]
fn a_pattern_over_either_limit_is_valid_and_matches_nothing() {
    let long = "a".repeat(PATTERN_MAX_BYTES + 1);
    let huge = "((a{100}){100}){100}";
    for pattern in [long.as_str(), huge] {
        let rule = rule(json!([{"op": "matches", "field": "notes", "value": pattern}]));
        assert!(rule.is_valid());
        assert!(!rule.is_match(&notes(&long), None));
    }
}

#[test]
fn what_the_regex_crate_lacks_never_matches() {
    // Look-around and back-references are JavaScript only.
    assert!(!matches("foo(?=bar)", "foobar"));
    assert!(!matches(r"(a)\1", "aa"));
    assert!(matches(r"^caf.\s\d+$", "Café 12"));
}

#[test]
fn an_unknown_operator_or_action_makes_the_rule_inert_not_an_error() {
    let unknown = rule(json!([
        {"op": "is", "field": "notes", "value": "x"},
        {"op": "soundsLike", "field": "notes", "value": "x"}
    ]));
    assert!(!unknown.is_valid());
    assert!(!unknown.is_match(&notes("x"), None));
    assert!(unknown.conditions().is_empty());
}
