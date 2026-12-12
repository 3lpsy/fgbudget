use serde_json::json;

use super::{Field, PlainAction, PlainCondition, PlainOp, RuleRow, RuleSpec};

fn row(conditions: &str, actions: &str) -> RuleRow {
    RuleRow {
        id: "rule-1".to_owned(),
        stage: Some("pre".to_owned()),
        conditions_op: Some("and".to_owned()),
        conditions: Some(conditions.to_owned()),
        actions: Some(actions.to_owned()),
        tombstone: false,
    }
}

#[test]
fn a_row_upstream_wrote_round_trips_byte_for_byte() {
    let conditions = r#"[{"op":"oneOf","field":"imported_description","value":["corner shop","CORNER 2"],"type":"string"},{"op":"isapprox","field":"amount","value":-1250,"type":"number","options":{"outflow":true}}]"#;
    let actions = r#"[{"op":"set","field":"description","value":"p1","type":"id"},{"op":"set-split-amount","field":null,"value":null,"type":"number","options":{"splitIndex":1,"method":"remainder"}}]"#;
    let stored = row(conditions, actions);
    let written = RuleSpec::parse(&stored).unwrap().to_row().unwrap();
    assert_eq!(written, stored);
}

#[test]
fn unknown_keys_ops_and_shapes_survive() {
    // A null value stays a null, a missing one stays missing, and what is not an object stays.
    let conditions = json!([
        {"op": "soundsLike", "field": "notes", "value": "x", "type": "string", "weight": 3},
        {"op": "is", "field": "description", "value": null},
        {"op": "onBudget", "field": "acct"},
        "not an object",
        7
    ]);
    let actions = json!([{"op": "set-tag", "value": {"deep": [1, 2.5]}, "options": null}]);
    let stored = row(&conditions.to_string(), &actions.to_string());
    let spec = RuleSpec::parse(&stored).unwrap();
    assert!(spec.conditions[3].json().is_string());

    assert_eq!(spec.to_row().unwrap(), stored);
}

#[test]
fn a_column_that_is_not_an_array_is_an_error_and_an_empty_one_is_no_items() {
    assert!(RuleSpec::parse(&row("{}", "[]")).is_err());
    assert!(RuleSpec::parse(&row("[", "[]")).is_err());
    assert!(
        RuleSpec::parse(&row("", "[]"))
            .unwrap()
            .conditions
            .is_empty()
    );
}

#[test]
fn only_plain_items_make_a_rule_the_api_can_edit_whole() {
    let conditions = json!([
        {"op": "is", "field": "description", "value": "p1", "type": "id"},
        {"op": "gt", "field": "amount", "value": -1250.0, "type": "number"}
    ]);
    let actions = json!([
        {"op": "set", "field": "category", "value": "c1", "type": "id", "options": {"splitIndex": 0}},
        {"op": "set", "field": "cleared", "value": true, "type": "boolean"}
    ]);
    let spec = RuleSpec::parse(&row(&conditions.to_string(), &actions.to_string())).unwrap();
    assert!(spec.is_plain());
    let amount = PlainCondition::read(&spec.conditions[1]).unwrap();
    let wanted = (Field::Amount, PlainOp::GreaterThan, "-1250");
    assert_eq!((amount.field, amount.op, amount.value.as_str()), wanted);
    let cleared = PlainAction::read(&spec.actions[1]).unwrap();
    assert_eq!(
        (cleared.field, cleared.value.as_str()),
        (Field::Cleared, "true")
    );

    // An inflow-only amount, a payee compared by "contains" and a date are not plain.
    let not_plain = [
        json!({"op": "is", "field": "amount", "value": 5, "options": {"inflow": true}}),
        json!({"op": "contains", "field": "description", "value": "p1"}),
        json!({"op": "is", "field": "date", "value": "2026-01-01"}),
    ];
    for condition in not_plain {
        let one = json!([condition]).to_string();
        let spec = RuleSpec::parse(&row(&one, &actions.to_string())).unwrap();
        assert!(!spec.is_plain(), "{condition}");
    }
    let later_part = json!([
        {"op": "set", "field": "category", "value": "c1", "options": {"splitIndex": 1}}
    ]);
    let spec = RuleSpec::parse(&row(&conditions.to_string(), &later_part.to_string())).unwrap();
    assert!(!spec.is_plain());
    let no_action = RuleSpec::parse(&row(&conditions.to_string(), "[]")).unwrap();
    assert!(!no_action.is_plain());
}
