//! `tests/vectors/rules.json`: upstream's own answers, and upstream's unit-test cases as data.

use std::collections::HashMap;

use chrono::NaiveDate;
use fgbudget_rules::{
    Mappings, Rule, RuleErrorKind, RuleRow, RuleSet, RuleSpec, Transaction, World, rank,
};
use serde::Deserialize;
use serde_json::{Value, json};

const VECTORS: &str = include_str!("../../../../tests/vectors/rules.json");

fn vectors() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}

fn list<T: for<'de> Deserialize<'de>>(value: &Value) -> Vec<T> {
    serde_json::from_value(value.clone()).unwrap()
}

fn row(id: &str, stage: &Value, op: &Value, conditions: &Value, actions: &Value) -> RuleRow {
    RuleRow {
        id: id.to_owned(),
        stage: stage.as_str().map(str::to_owned),
        conditions_op: op.as_str().map(str::to_owned),
        conditions: Some(conditions.to_string()),
        actions: Some(actions.to_string()),
        tombstone: false,
    }
}

fn single(conditions: &Value, actions: &Value, op: &Value) -> Rule {
    Rule::from_row(
        &row("r", &Value::Null, op, conditions, actions),
        &Mappings::new(),
    )
}

fn counting_world() -> World {
    let mut next = 0;
    World::new(move || {
        next += 1;
        format!("minted-{next}")
    })
}

/// The shape the vectors use: integral numbers as integers, flags only when set.
fn canon(value: Value) -> Value {
    match value {
        Value::Array(items) => items.into_iter().map(canon).collect(),
        Value::Object(map) => map
            .into_iter()
            .filter(|(key, value)| {
                let unset = ["is_parent", "is_child", "tombstone"].contains(&key.as_str())
                    && *value == json!(false);
                // Not part of fgbudget's model of a transaction.
                !unset && key != "transfer_id"
            })
            .map(|(key, value)| (key, canon(value)))
            .collect(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if n.is_f64() && f.fract() == 0.0 => json!(f as i64),
            _ => Value::Number(n),
        },
        other => other,
    }
}

/// Compares, binding each `$new<n>` in the vectors to the id minted here for the same thing.
fn same(expected: &Value, actual: &Value, minted: &mut HashMap<String, String>) -> bool {
    match (expected, actual) {
        (Value::String(e), Value::String(a)) if e.starts_with("$new") => {
            minted.entry(e.clone()).or_insert_with(|| a.clone()) == a
        }
        (Value::Array(e), Value::Array(a)) => {
            e.len() == a.len() && e.iter().zip(a).all(|(e, a)| same(e, a, minted))
        }
        (Value::Object(e), Value::Object(a)) => {
            e.len() == a.len()
                && e.iter()
                    .all(|(key, e)| a.get(key).is_some_and(|a| same(e, a, minted)))
        }
        _ => expected == actual,
    }
}

fn run_one(rules: &RuleSet, transaction: &Value, world: &mut World) -> Value {
    let transaction: Transaction = serde_json::from_value(transaction.clone()).unwrap();
    let outcome = rules.run(&transaction, world).unwrap();
    canon(serde_json::to_value(outcome.transaction).unwrap())
}

#[test]
fn ported_conditions() {
    let cases = vectors()["ported"]["conditions"].clone();
    assert_eq!(cases.as_array().unwrap().len(), 38);
    for case in cases.as_array().unwrap() {
        let rule = single(&json!([case["condition"]]), &json!([]), &Value::Null);
        assert!(rule.is_valid(), "{}", case["name"]);
        for (transaction, expected) in list::<(Transaction, bool)>(&case["cases"]) {
            assert_eq!(
                rule.is_match(&transaction, None),
                expected,
                "{} {transaction:?}",
                case["name"]
            );
        }
    }
}

#[test]
fn ported_validity() {
    let cases = vectors()["ported"]["validity"].clone();
    assert_eq!(cases.as_array().unwrap().len(), 27);
    for case in cases.as_array().unwrap() {
        let text = |raw: &str, parsed: &str| {
            case[raw]
                .as_str()
                .map_or_else(|| case[parsed].to_string(), str::to_owned)
        };
        let row = RuleRow {
            conditions: Some(text("raw_conditions", "conditions")),
            actions: Some(text("raw_actions", "actions")),
            ..RuleRow::default()
        };
        let rule = Rule::from_row(&row, &Mappings::new());
        let kind = rule
            .invalid_reason()
            .map(|error| format!("{:?}", error.kind));
        assert_eq!(kind.as_deref(), case["error"].as_str(), "{}", case["name"]);
        // A refused rule still round-trips when its columns parse at all.
        if let Ok(spec) = RuleSpec::parse(&row) {
            assert_eq!(
                spec.to_row().unwrap().conditions,
                row.conditions,
                "{}",
                case["name"]
            );
        }
    }
    assert_eq!(format!("{:?}", RuleErrorKind::Unsupported), "Unsupported");
}

#[test]
fn ported_rank() {
    for case in vectors()["ported"]["rank"].as_array().unwrap() {
        let rules: Vec<Rule> = case["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|rule| {
                let id = rule["id"].as_str().unwrap();
                Rule::from_row(
                    &row(
                        id,
                        &Value::Null,
                        &Value::Null,
                        &rule["conditions"],
                        &json!([]),
                    ),
                    &Mappings::new(),
                )
            })
            .collect();
        let order: Vec<&str> = rank(&rules).iter().map(|rule| rule.id.as_str()).collect();
        assert_eq!(json!(order), case["order"], "{}", case["name"]);
    }
}

#[test]
fn ported_exec_and_splits() {
    let ported = vectors()["ported"].clone();
    assert_eq!(ported["exec"].as_array().unwrap().len(), 7);
    for case in ported["exec"].as_array().unwrap() {
        let rows: Vec<RuleRow> = match case["rules"].as_array() {
            Some(rules) => rules
                .iter()
                .map(|r| {
                    row(
                        r["id"].as_str().unwrap(),
                        &r["stage"],
                        &Value::Null,
                        &r["conditions"],
                        &r["actions"],
                    )
                })
                .collect(),
            None => vec![row(
                "r",
                &Value::Null,
                &case["conditions_op"],
                &case["conditions"],
                &case["actions"],
            )],
        };
        let rules = RuleSet::from_rows(&rows, &Mappings::new());
        for (transaction, expected) in list::<(Value, Value)>(&case["cases"]) {
            let actual = run_one(&rules, &transaction, &mut counting_world());
            assert_eq!(actual, expected, "{}", case["name"]);
        }
    }

    assert_eq!(ported["splits"].as_array().unwrap().len(), 6);
    for case in ported["splits"].as_array().unwrap() {
        let rows = [row(
            "r",
            &Value::Null,
            &Value::Null,
            &json!([case["condition"]]),
            &case["actions"],
        )];
        let rules = RuleSet::from_rows(&rows, &Mappings::new());
        for split in case["cases"].as_array().unwrap() {
            let actual = run_one(&rules, &split["transaction"], &mut counting_world());
            let children = actual["subtransactions"].as_array().unwrap();
            let wanted = split["subtransactions"].as_array().unwrap();
            assert_eq!(children.len(), wanted.len(), "{}", case["name"]);
            for (child, wanted) in children.iter().zip(wanted) {
                for (key, value) in wanted.as_object().unwrap() {
                    assert_eq!(&child[key], value, "{}", case["name"]);
                }
            }
            // Upstream's tests state the shortfall for some cases only.
            if !split["difference"].is_null() {
                assert_eq!(
                    actual["error"]["difference"], split["difference"],
                    "{}",
                    case["name"]
                );
            }
        }
    }
}

fn machine_world(world: &Value) -> (World, Mappings) {
    let mut out = counting_world();
    out.accounts_offbudget = serde_json::from_value(world["accounts"].clone()).unwrap();
    out.category_groups = serde_json::from_value(world["categories"].clone()).unwrap();
    out.schedule_rules = serde_json::from_value(world["schedules"].clone()).unwrap();
    for payee in world["payees"].as_array().unwrap() {
        let (id, name) = (
            payee["id"].as_str().unwrap(),
            payee["name"].as_str().unwrap(),
        );
        out.payee_names.insert(id.to_owned(), name.to_owned());
        if payee["tombstone"] == json!(0) {
            out.payee_ids_by_name
                .insert(name.to_lowercase(), id.to_owned());
        }
    }
    (
        out,
        serde_json::from_value(world["mappings"].clone()).unwrap(),
    )
}

#[test]
fn machine_run() {
    let machine = vectors()["machine"].clone();
    let (mut world, mappings) = machine_world(&machine["world"]);
    let base: Vec<RuleRow> = list(&machine["base_rules"]);
    let mut minted = HashMap::new();
    let (mut cases, mut transactions) = (0, 0);
    for case in machine["run"].as_array().unwrap() {
        let mut rows = base.clone();
        rows.extend(list::<RuleRow>(&case["rules"]));
        let rules = RuleSet::from_rows(&rows, &mappings);
        cases += 1;
        for step in case["transactions"].as_array().unwrap() {
            transactions += 1;
            let name = format!("{} #{transactions}: {}", case["name"], step["transaction"]);
            let transaction: Transaction =
                serde_json::from_value(step["transaction"].clone()).unwrap();
            let created = world.created_payees.len();
            match rules.run(&transaction, &mut world) {
                Err(_) => assert!(step["error"].is_string(), "{name}"),
                Ok(outcome) => {
                    let actual = canon(serde_json::to_value(outcome.transaction).unwrap());
                    let expected = canon(step["expected"].clone());
                    assert!(
                        same(&expected, &actual, &mut minted),
                        "{name}\n want {expected}\n got  {actual}"
                    );
                    assert!(outcome.skipped.is_empty(), "{name}");
                }
            }
            let created = (world.created_payees.len() - created) as u64;
            assert_eq!(Some(created), step["created_payees"].as_u64(), "{name}");
        }
    }
    assert_eq!((cases, transactions), (94, 258));
}

#[test]
fn machine_recurring_dates() {
    let recur = vectors()["machine"]["recur"].clone();
    assert_eq!(recur.as_array().unwrap().len(), 28);
    for case in recur.as_array().unwrap() {
        let condition = json!([{"op": case["op"], "field": "date", "value": case["config"]}]);
        let rule = single(&condition, &json!([]), &Value::Null);
        assert!(rule.is_valid(), "{}", case["name"]);
        let dates: Vec<String> = match case["dates"]["list"].as_array() {
            Some(_) => list(&case["dates"]["list"]),
            None => {
                let from = case["dates"]["from"].as_str().unwrap();
                let from = NaiveDate::parse_from_str(from, "%Y-%m-%d").unwrap();
                let days = case["dates"]["days"].as_u64().unwrap() as usize;
                from.iter_days()
                    .take(days)
                    .map(|day| day.to_string())
                    .collect()
            }
        };
        let matches: String = dates
            .iter()
            .map(|date| {
                let transaction: Transaction =
                    serde_json::from_value(json!({"date": date})).unwrap();
                if rule.is_match(&transaction, None) {
                    '1'
                } else {
                    '0'
                }
            })
            .collect();
        assert_eq!(
            matches,
            case["matches"].as_str().unwrap(),
            "{} {}",
            case["name"],
            case["op"]
        );
    }
}

fn matched_texts(pattern: &Value, texts: &[String]) -> Vec<usize> {
    let rule = single(
        &json!([{"op": "matches", "field": "notes", "value": pattern}]),
        &json!([]),
        &Value::Null,
    );
    assert!(rule.is_valid(), "{pattern}");
    let hit = |text: &String| {
        let transaction: Transaction = serde_json::from_value(json!({"notes": text})).unwrap();
        rule.is_match(&transaction, None)
    };
    (0..texts.len())
        .filter(|index| hit(&texts[*index]))
        .collect()
}

#[test]
fn machine_regex() {
    let regex = vectors()["machine"]["regex"].clone();
    let texts: Vec<String> = list(&regex["texts"]);
    assert_eq!(regex["patterns"].as_array().unwrap().len(), 158);
    for case in regex["patterns"].as_array().unwrap() {
        let wanted: Vec<usize> = list(&case["matches"]);
        assert_eq!(
            matched_texts(&case["pattern"], &texts),
            wanted,
            "{}",
            case["pattern"]
        );
    }
    // Patterns JavaScript runs and fgbudget refuses: they match nothing here.
    assert_eq!(regex["unsupported"].as_array().unwrap().len(), 10);
    for case in regex["unsupported"].as_array().unwrap() {
        assert!(
            matched_texts(&case["pattern"], &texts).is_empty(),
            "{}",
            case["pattern"]
        );
    }
}
