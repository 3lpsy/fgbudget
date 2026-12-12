use crate::{Actions, ConditionKind, Facts, Reader, Rule, RuleError, StoredCondition, pick, test};

fn condition(kind: ConditionKind, value: &str) -> StoredCondition {
    StoredCondition {
        kind,
        value: value.to_owned(),
    }
}

fn facts() -> Facts {
    Facts::new(
        Some("Orders@Shop.Example.test"),
        Some("robin@example.test"),
        &["receipts+robin@in.example.test".to_owned()],
        "Fwd: Your Order #A-1042 has shipped",
    )
}

fn rule(id: &str, conditions: &[StoredCondition]) -> Rule {
    Rule::new(id, id, conditions, Actions::default()).expect("a valid rule")
}

#[test]
fn every_kind_compares_without_case() {
    let holding = [
        condition(ConditionKind::SenderIs, "orders@shop.example.test"),
        condition(ConditionKind::SenderEndsWith, "example.test"),
        condition(ConditionKind::SenderEndsWith, "@shop.example.test"),
        condition(ConditionKind::ForwarderIs, "ROBIN@example.test"),
        condition(ConditionKind::RecipientIs, "receipts+robin@in.example.test"),
        condition(ConditionKind::SubjectContains, "order SHIPPED"),
        condition(ConditionKind::SubjectMatches, r"order #[a-z]-\d+"),
    ];
    assert_eq!(test(&holding, &facts()), Ok(vec![true; 7]));
    let failing = [
        condition(ConditionKind::SenderIs, "shop.example.test"),
        condition(ConditionKind::SenderEndsWith, "ample.test"),
        condition(ConditionKind::ForwarderIs, "sam@example.test"),
        condition(ConditionKind::RecipientIs, "robin@example.test"),
        condition(ConditionKind::SubjectContains, "order refunded"),
        condition(ConditionKind::SubjectMatches, "^order"),
    ];
    assert_eq!(test(&failing, &facts()), Ok(vec![false; 6]));
}

#[test]
fn the_first_rule_whose_conditions_all_hold_takes_the_message() {
    let rules = [
        rule(
            "both",
            &[
                condition(ConditionKind::SenderEndsWith, "example.test"),
                condition(ConditionKind::SubjectContains, "refund"),
            ],
        ),
        rule(
            "domain",
            &[condition(ConditionKind::SenderEndsWith, "example.test")],
        ),
        rule(
            "subject",
            &[condition(ConditionKind::SubjectContains, "order")],
        ),
    ];
    assert_eq!(
        pick(&rules, &facts()).map(|rule| rule.id.as_str()),
        Some("domain")
    );
    assert!(pick(&rules[..1], &facts()).is_none());
}

#[test]
fn a_message_without_a_sender_matches_no_sender_condition() {
    let facts = Facts::new(None, None, &[], "Receipt");
    let conditions = [
        condition(ConditionKind::SenderIs, "a@example.test"),
        condition(ConditionKind::SenderEndsWith, "example.test"),
        condition(ConditionKind::ForwarderIs, "a@example.test"),
        condition(ConditionKind::RecipientIs, "a@example.test"),
    ];
    assert_eq!(test(&conditions, &facts), Ok(vec![false; 4]));
}

#[test]
fn bad_rules_are_refused_whole() {
    assert_eq!(test(&[], &facts()), Err(RuleError::Conditions));
    let eleven = vec![condition(ConditionKind::SubjectContains, "a"); 11];
    assert_eq!(test(&eleven, &facts()), Err(RuleError::Conditions));
    for value in ["", "   ", "tab\there", &"x".repeat(201)] {
        let bad = [condition(ConditionKind::SubjectContains, value)];
        assert_eq!(test(&bad, &facts()), Err(RuleError::Value), "{value:?}");
    }
    let unclosed = [condition(ConditionKind::SubjectMatches, "order (")];
    assert_eq!(test(&unclosed, &facts()), Err(RuleError::Pattern));
    // A pattern that would compile to far more than the limit is refused, not built.
    let huge = [condition(
        ConditionKind::SubjectMatches,
        r"\w{1000}\w{1000}\w{1000}",
    )];
    assert_eq!(test(&huge, &facts()), Err(RuleError::Pattern));
}

#[test]
fn stored_json_round_trips_and_bad_json_is_refused() {
    let conditions = serde_json::to_string(&[condition(ConditionKind::SenderIs, "a@example.test")])
        .expect("json");
    let actions = Actions {
        ignore: false,
        payee_id: Some("payee-1".to_owned()),
        category_id: None,
        account_id: None,
        reader: Reader::Patterns,
    };
    let actions = serde_json::to_string(&actions).expect("json");
    let compiled = Rule::compile("r1", "Shop", &conditions, &actions).expect("compiles");
    assert_eq!(compiled.actions.reader, Reader::Patterns);
    assert!(!compiled.actions.reader.is_model());
    assert_eq!(
        Rule::compile("r1", "Shop", "{", &actions).err(),
        Some(RuleError::Stored)
    );
    let unknown = r#"[{"kind":"body_contains","value":"x"}]"#;
    assert_eq!(
        Rule::compile("r1", "Shop", unknown, &actions).err(),
        Some(RuleError::Stored)
    );
}
