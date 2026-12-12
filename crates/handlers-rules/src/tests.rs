use fgbudget_config::{Locale, NumberFormat};

use super::words::money;

#[test]
fn rule_sentence_money_follows_the_configured_fraction_and_decimal_mark() {
    let usd = Locale::default();
    assert_eq!(money("8450", &usd), "84.50");
    assert_eq!(money("-5", &usd), "-0.05");
    assert_eq!(money("not a number", &usd), "not a number");
    let euro = Locale {
        number_format: NumberFormat::DotComma,
        ..Locale::default()
    };
    assert_eq!(money("125050", &euro), "1250,50");
    let yen = Locale {
        decimal_places: 0,
        ..Locale::default()
    };
    assert_eq!(money("-1250", &yen), "-1250");
    let dinar = Locale {
        decimal_places: 3,
        ..Locale::default()
    };
    assert_eq!(money("1500", &dinar), "1.500");
}

#[test]
fn edited_text_conditions_execute_as_literals_in_actual_rules() {
    use super::convert::{condition_data, condition_json};
    use fgbudget_rules::{Item, Mappings, PlainCondition, RuleSet, RuleSpec, Transaction, World};
    use fgbudget_wire::{ConditionData, ConditionField, ConditionOp};
    use serde_json::json;

    let literal = r"Café.[x]+$\🦀";
    let needle = literal.to_lowercase();
    for field in [
        ConditionField::Notes,
        ConditionField::ImportedPayee,
        ConditionField::Payee,
    ] {
        for (op, results) in [
            (ConditionOp::Contains, [true, true, true, false]),
            (ConditionOp::StartsWith, [true, false, false, false]),
            (ConditionOp::EndsWith, [false, true, false, false]),
            (ConditionOp::DoesNotContain, [false, false, false, true]),
        ] {
            let condition = ConditionData {
                field,
                op,
                value: literal.into(),
                value_to: None,
            };
            let item = Item::new(condition_json(&condition).unwrap()).unwrap();
            assert_eq!(condition_data(&item), Some(condition));
            let action = Item::new(json!({"field":"cleared","op":"set","value":true})).unwrap();
            let spec = RuleSpec {
                id: "r".into(),
                conditions: vec![item],
                actions: vec![action],
                ..RuleSpec::default()
            };
            let rules = RuleSet::from_rows(&[spec.to_row().unwrap()], &Mappings::new());
            for (text, expected) in [
                format!("{needle} END"),
                format!("BEGIN {needle}"),
                format!(" {needle} "),
                String::from("café0xxx"),
            ]
            .into_iter()
            .zip(results)
            {
                let mut world = World::new(|| "unused".into());
                world.add_payee("stable-id", &text);
                let transaction: Transaction = serde_json::from_value(
                    json!({"imported_payee":text, "notes":text,"payee":"stable-id"}),
                )
                .unwrap();
                assert_eq!(
                    rules.run(&transaction, &mut world).unwrap().applied.len() == 1,
                    expected,
                    "{field:?} {op:?} {text}"
                );
            }
        }
    }
    for raw in [r"^(?:shop.*)", r"(?:sh\d)$", "shop$"] {
        let item = Item::new(json!({"field":"notes","op":"matches","value":raw})).unwrap();
        assert!(PlainCondition::read(&item).is_none());
    }
}

#[test]
fn signed_ranges_round_trip_and_match_their_endpoints() {
    use super::convert::{condition_data, condition_json};
    use fgbudget_rules::{Item, Mappings, Rule, RuleSpec, Transaction};
    use fgbudget_wire::{ConditionData, ConditionField, ConditionOp};
    use serde_json::json;

    let mut range = ConditionData {
        field: ConditionField::Amount,
        op: ConditionOp::IsBetween,
        value: "-10000".into(),
        value_to: Some("-9000".into()),
    };
    let stored = condition_json(&range).unwrap();
    assert_eq!(stored["value"], json!({"num1":-10000, "num2":-9000}));
    let mut reversed = stored.clone();
    reversed["value"] = json!({"num1":-9000,"num2":-10000});
    for raw in [stored, reversed] {
        let item = Item::new(raw).unwrap();
        assert_eq!(condition_data(&item).unwrap(), range);
        let rule = Rule::from_spec(
            &RuleSpec {
                conditions: vec![item],
                ..RuleSpec::default()
            },
            &Mappings::new(),
        );
        for (amount, expected) in [
            (-10001, false),
            (-10000, true),
            (-9555, true),
            (-9000, true),
            (-8999, false),
            (0, false),
        ] {
            let t: Transaction = serde_json::from_value(json!({"amount":amount})).unwrap();
            assert_eq!(rule.is_match(&t, None), expected, "{amount}");
        }
    }
    range.value_to = Some("-10001".into());
    assert!(condition_json(&range).is_err());
    range.value_to = Some("0".into());
    assert!(condition_json(&range).is_ok());
    range.op = ConditionOp::LessThan;
    assert!(condition_json(&range).is_err());
    range.value = "-9000".into();
    range.value_to = None;
    let item = Item::new(condition_json(&range).unwrap()).unwrap();
    let rule = Rule::from_spec(
        &RuleSpec {
            conditions: vec![item],
            ..RuleSpec::default()
        },
        &Mappings::new(),
    );
    for (amount, expected) in [(-9001, true), (-9000, false), (0, false)] {
        let t: Transaction = serde_json::from_value(json!({"amount":amount})).unwrap();
        assert_eq!(rule.is_match(&t, None), expected);
    }
}

#[test]
fn changing_one_value_keeps_extensions_on_each_reordered_rule_row() {
    use fgbudget_handlers::lookup::Lookup;
    use fgbudget_rules::{RuleRow, RuleSpec};
    use fgbudget_wire::RuleStoreData;
    use serde_json::json;

    let original = RuleSpec::parse(&RuleRow {
        id: "r".into(),
        stage: Some("post".into()),
        conditions_op: Some("and".into()),
        tombstone: false,
        conditions: Some(
            json!([
                {"op":"contains","field":"notes","value":"first","client":"one"},
                {"op":"contains","field":"notes","value":"second","client":"two"}
            ])
            .to_string(),
        ),
        actions: Some(
            json!([
                {"op":"set","field":"notes","value":"old","client":true,"options":{"splitIndex":0}}
            ])
            .to_string(),
        ),
    })
    .unwrap();
    let changed: RuleStoreData = serde_json::from_value(json!({
        "match":"any","conditions":[{"field":"notes","op":"contains","value":"new"},
                                   {"field":"notes","op":"contains","value":"first"}],
        "actions":[{"field":"notes","value":"replacement"}]
    }))
    .unwrap();
    let lookup = Lookup {
        accounts: Default::default(),
        payees: Default::default(),
        categories: Default::default(),
    };
    let updated = super::enter::entered_spec("r", &changed, Some(&original), &lookup).unwrap();
    assert_eq!(updated.stage, original.stage);
    assert_eq!(updated.conditions[0].json()["client"], "two");
    assert_eq!(updated.conditions[0].json()["value"], "new");
    assert_eq!(updated.conditions[1], original.conditions[0]);
    assert_eq!(updated.actions[0].json()["client"], true);
    assert_eq!(
        updated.actions[0].json()["options"],
        json!({"splitIndex":0})
    );
}
