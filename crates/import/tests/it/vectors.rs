//! `tests/vectors/import.json`: upstream's own answers, upstream's test cases as data, and the
//! cases derived by hand.

use std::collections::HashMap;

use fgbudget_import::{
    Batch, Decision, Existing, ImportError, Incoming, ManualMatch, Options, PayeeNames, Plan,
    Update, normalize_file, reconcile,
};
use fgbudget_rules::{Mappings, RuleRow, RuleSet, Slot, Transaction, World};
use serde_json::{Value, json};

const VECTORS: &str = include_str!("../../../../tests/vectors/import.json");

fn vectors() -> Value {
    serde_json::from_str(VECTORS).unwrap()
}

fn list<T: for<'de> serde::Deserialize<'de>>(value: &Value) -> Vec<T> {
    serde_json::from_value(value.clone()).unwrap()
}

fn world(case: &Value) -> World {
    let mut next = 0;
    let mut world = World::new(move || {
        next += 1;
        format!("minted-{next}")
    });
    for payee in case["payees"].as_array().unwrap() {
        let (id, name) = (
            payee["id"].as_str().unwrap(),
            payee["name"].as_str().unwrap(),
        );
        world.payee_names.insert(id.to_owned(), name.to_owned());
        if payee["deleted"] != json!(true) {
            world
                .payee_ids_by_name
                .insert(name.to_lowercase(), id.to_owned());
        }
    }
    world
}

fn options(case: &Value) -> (Options, PayeeNames) {
    let given = &case["options"];
    let flag = |key: &str, default: bool| given[key].as_bool().unwrap_or(default);
    let manual = &given["manual_match"];
    let options = Options {
        strict_id_checking: flag("strict_id_checking", true),
        reimport_deleted: flag("reimport_deleted", true),
        default_cleared: flag("default_cleared", true),
        update_dates: flag("update_dates", false),
        settle_pending: false,
        held_match: None,
        transfer_days: None,
        manual_match: manual.is_object().then(|| ManualMatch {
            tolerance_minor: manual["tolerance_minor"].as_i64().unwrap(),
            tolerance_bps: manual["tolerance_bps"].as_u64().unwrap() as u32,
            days: manual["days"].as_u64().unwrap() as u32,
        }),
    };
    let names = if flag("title_case", true) {
        PayeeNames::TitleCase
    } else {
        PayeeNames::Original
    };
    (options, names)
}

fn run(case: &Value, world: &mut World) -> Result<Plan, ImportError> {
    let (options, names) = options(case);
    let mappings: Mappings = match case["mappings"].is_object() {
        true => serde_json::from_value(case["mappings"].clone()).unwrap(),
        false => Mappings::new(),
    };
    let rules = RuleSet::from_rows(&list::<RuleRow>(&case["rules"]), &mappings);
    let batch: Batch = normalize_file(
        &list::<Incoming>(&case["incoming"]),
        "account",
        names,
        world,
    )?;
    reconcile(
        batch,
        &list::<Existing>(&case["existing"]),
        &rules,
        world,
        &options,
    )
}

fn text(slot: &Slot<String>) -> Value {
    slot.value().map_or(Value::Null, |text| json!(text))
}

/// The stored row a plan's insert makes, in the vectors' shape.
fn added(t: &Transaction, imported_id: &Option<String>, raw: &Option<String>) -> Value {
    json!({
        "date": text(&t.date),
        "amount": t.amount.value(),
        "payee": text(&t.payee),
        "category": text(&t.category),
        "notes": text(&t.notes),
        "imported_id": imported_id,
        "imported_payee": text(&t.imported_payee),
        "cleared": t.cleared.value() == Some(&true),
        "reconciled": t.reconciled.value() == Some(&true),
        "is_parent": t.is_parent,
        "is_child": t.is_child,
        "tombstone": t.tombstone,
        "raw_synced_data": raw,
        "error": t.error.as_ref().map(|error| error.difference),
        "sort_order": t.sort_order.map(|order| order as i64),
    })
}

/// The stored row after a plan's update, in the vectors' shape.
fn updated(row: &Existing, fields: &Update) -> Value {
    let mut after = serde_json::to_value(row).unwrap();
    let written = serde_json::to_value(fields).unwrap();
    for (key, value) in written.as_object().unwrap() {
        // The date and the amount are written only when the update carries them.
        if !(value.is_null() && ["date", "amount"].contains(&key.as_str())) {
            after[key] = value.clone();
        }
    }
    after
}

/// Compares the columns `wanted` lists. A payee is compared by name, since new ids differ.
fn assert_row(wanted: &Value, actual: &Value, names: &HashMap<String, String>, context: &str) {
    for (key, wanted) in wanted.as_object().unwrap() {
        let mut actual = actual[key].clone();
        let mut wanted = wanted.clone();
        if key == "payee" {
            let name = |value: &Value| match value.as_str() {
                Some(id) => json!(
                    names
                        .get(id)
                        .map_or(id.strip_prefix("payee:").unwrap_or(id), String::as_str)
                ),
                None => Value::Null,
            };
            (actual, wanted) = (name(&actual), name(&wanted));
        }
        // The vectors' inserts do not state the id or, for a parent, the order.
        if key == "id" || (key == "sort_order" && wanted.is_null()) {
            continue;
        }
        assert_eq!(actual, wanted, "{context}: {key}");
    }
}

fn check(case: &Value) {
    let name = case["name"].as_str().unwrap();
    let mut world = world(case);
    let plan = match run(case, &mut world) {
        Ok(plan) => plan,
        Err(error) => {
            let kind = format!("{error:?}");
            assert_eq!(
                kind.split([' ', '(']).next(),
                case["error"].as_str(),
                "{name}"
            );
            return;
        }
    };
    assert!(case["error"].is_null(), "{name}");
    let existing: Vec<Existing> = list(&case["existing"]);
    let mut names = world.payee_names.clone();
    names.extend(
        plan.new_payees
            .iter()
            .map(|payee| (payee.id.clone(), payee.name.clone())),
    );

    let expected = case["expected"].as_array().unwrap();
    assert_eq!(plan.entries.len(), expected.len(), "{name}");
    let mut children = Vec::new();
    for (index, (entry, wanted)) in plan.entries.iter().zip(expected).enumerate() {
        let context = format!("{name} #{index}");
        assert_eq!(entry.source, index, "{context}");
        match (&entry.decision, wanted["kind"].as_str().unwrap()) {
            (
                Decision::Add {
                    transaction,
                    subtransactions,
                    imported_id,
                    raw_synced_data,
                    ..
                },
                "add",
            ) => {
                assert_row(
                    &wanted["after"],
                    &added(transaction, imported_id, raw_synced_data),
                    &names,
                    &context,
                );
                let splits = wanted["children"].as_array().map_or(&[][..], Vec::as_slice);
                assert_eq!(subtransactions.len(), splits.len(), "{context}");
                for (child, wanted) in subtransactions.iter().zip(splits) {
                    assert_row(wanted, &added(child, &None, &None), &names, &context);
                    assert_eq!(child.parent_id, transaction.id, "{context}");
                }
            }
            (
                Decision::Update {
                    id,
                    kind,
                    fields,
                    children: passed,
                    ..
                },
                "update",
            ) => {
                assert_eq!(json!(id), wanted["id"], "{context}");
                if let Some(wanted) = wanted["match"].as_str() {
                    assert_eq!(format!("{kind:?}"), wanted, "{context}");
                }
                let row = existing.iter().find(|row| row.id == *id).unwrap();
                assert_row(&wanted["after"], &updated(row, fields), &names, &context);
                children.extend(passed.iter().cloned());
            }
            (Decision::Unchanged { .. } | Decision::Locked { .. }, "ignored") => {}
            (Decision::Dropped, "dropped") => {}
            (decision, kind) => panic!("{context}: wanted {kind}, got {decision:?}"),
        }
    }

    let passed = case["updated_children"].as_array().unwrap();
    assert_eq!(children.len(), passed.len(), "{name}");
    for (child, wanted) in children.iter().zip(passed) {
        // The vectors hold the child as stored afterwards; the plan holds only what it writes.
        let mut written = serde_json::to_value(child).unwrap();
        written
            .as_object_mut()
            .unwrap()
            .retain(|_, value| !value.is_null());
        assert_eq!(written["id"], wanted["id"], "{name}");
        assert_row(&written, wanted, &names, name);
    }
    let mut created: Vec<&str> = plan
        .new_payees
        .iter()
        .map(|payee| payee.name.as_str())
        .collect();
    created.extend(world.created_payees.iter().map(|(_, name)| name.as_str()));
    created.sort_unstable();
    assert_eq!(json!(created), case["created_payees"], "{name}");
}

#[test]
fn machine_reconcile() {
    let cases = vectors()["machine"]["reconcile"].clone();
    assert_eq!(cases.as_array().unwrap().len(), 36);
    cases.as_array().unwrap().iter().for_each(check);
}

#[test]
fn ported_reconcile() {
    let cases = vectors()["ported"].clone();
    assert_eq!(cases.as_array().unwrap().len(), 9);
    cases.as_array().unwrap().iter().for_each(check);
}

#[test]
fn derived_reconcile_and_manual_match() {
    let cases = vectors()["derived"].clone();
    assert_eq!(cases.as_array().unwrap().len(), 10);
    cases.as_array().unwrap().iter().for_each(check);
}
