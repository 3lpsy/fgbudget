use fgbudget_wire::{
    InboxPageQuery, MailPageQuery, ProposalPageQuery, RecurringPageQuery, RecurringUpcomingQuery,
    SearchPageQuery, TransactionQuery,
};
use fgbudget_wire_meta::ApiError;
use serde_json::{Value as Json, json};
use validator::{ValidationError, ValidationErrors};

use crate::propose::store_data;
use crate::read::query;
use crate::schema::check_object;
use crate::tool::Job;
use crate::{Class, MAX_ANSWER_BYTES, Outcome, TOO_LARGE_CODE, Tool, catalog, find};

fn tool(name: &str) -> &'static Tool {
    find(name).unwrap()
}

fn refusal(name: &str, arguments: Json) -> String {
    check_object(&arguments, tool(name).props).unwrap_err().0
}

#[test]
fn tools_catalog_is_unique_snake_case_and_lists_reads_first() {
    let names: Vec<&str> = catalog().map(|tool| tool.name).collect();
    let mut unique = names.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), names.len(), "each name once");
    for name in &names {
        let is_snake = name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
        assert!(is_snake && name.len() <= 64, "{name}");
    }
    let classes: Vec<Class> = catalog().map(|tool| tool.class).collect();
    let rank = |class: &Class| match class {
        Class::Read => 0,
        Class::Propose => 1,
        Class::Write => 2,
    };
    assert!(
        classes
            .windows(2)
            .all(|pair| rank(&pair[0]) <= rank(&pair[1]))
    );
}

#[test]
fn tools_propose_each_kind_by_its_own_name_and_none_approves() {
    for tool in catalog().filter(|tool| tool.class == Class::Propose) {
        let kind = match tool.job {
            Job::Propose(kind) | Job::ProposeChange(kind) => kind,
            _ => panic!("{} is not a proposal", tool.name),
        };
        assert_eq!(tool.name.strip_prefix("propose_"), Some(kind));
        assert!(
            tool.description.contains("a person approves"),
            "{}",
            tool.name
        );
    }
    assert!(catalog().all(|tool| {
        !["approve_proposal", "reject_proposal", "decide_proposal"].contains(&tool.name)
    }));
}

#[test]
fn tools_schema_is_a_closed_object_with_what_the_check_requires() {
    for tool in catalog() {
        let schema = tool.input_schema();
        assert_eq!(schema["type"], "object", "{}", tool.name);
        assert_eq!(schema["additionalProperties"], false, "{}", tool.name);
        let required: Vec<&str> = tool
            .props
            .iter()
            .filter(|p| p.required)
            .map(|p| p.name)
            .collect();
        assert_eq!(schema["required"], json!(required), "{}", tool.name);
    }
    let rule = tool("propose_create_rule").input_schema();
    let condition = &rule["properties"]["rule"]["properties"]["conditions"]["items"];
    assert_eq!(condition["additionalProperties"], false);
    assert_eq!(condition["properties"]["op"]["enum"][3], "greater_than");
    let set = tool("propose_set_category").input_schema();
    assert_eq!(
        set["properties"]["category_id"]["type"],
        json!(["string", "null"])
    );
    let month = tool("get_month").input_schema();
    assert_eq!(
        month["properties"]["month"]["pattern"],
        "^[0-9]{4}-[0-9]{2}$"
    );
}

#[test]
fn tools_check_refuses_by_the_schema_and_never_repeats_the_arguments() {
    assert!(check_object(&json!({}), tool("search_transactions").props).is_ok());
    let unknown = refusal("search_transactions", json!({"secret_field_xyz": 1}));
    assert!(
        !unknown.contains("secret_field_xyz") && unknown.contains("account_id"),
        "{unknown}"
    );
    for (arguments, words) in [
        (json!({"size": 0}), "size must be an integer from 1 to 100"),
        (
            json!({"size": 101}),
            "size must be an integer from 1 to 100",
        ),
        (json!({"size": 2.0}), "size must be an integer"),
        (json!({"size": "5"}), "size must be an integer"),
        (
            json!({"from": "2026-1-05"}),
            "from must be 10 to 10 characters",
        ),
        (
            json!({"from": "2026/01/05"}),
            "from must be a date written YYYY-MM-DD",
        ),
        (
            json!({"account_id": ""}),
            "account_id must be 1 to 128 characters",
        ),
        (json!({"account_id": "a\u{7}b"}), "account_id must be an id"),
        (
            json!({"uncleared": "yes"}),
            "uncleared must be true or false",
        ),
        (json!({"budget": null}), "budget must be a string"),
    ] {
        let refused = refusal("search_transactions", arguments);
        assert!(refused.starts_with(words), "{refused}");
    }
    assert_eq!(refusal("get_month", json!({})), "month is required");
    assert!(refusal("list_budgets", json!([])).contains("must be an object"));
    let deep = json!({"rule": {"match": "all", "conditions": [{"field": "payee", "op": "near",
        "value": "x"}], "actions": [{"field": "notes", "value": "y"}]}});
    let refused = refusal("propose_create_rule", deep);
    assert!(
        refused.starts_with("rule.conditions[0].op must be one of"),
        "{refused}"
    );
    assert!(!refused.contains("near"), "{refused}");
}

#[test]
fn tools_read_arguments_that_pass_the_schema_are_the_routes_queries() {
    let full = json!({"budget": "b1", "account_id": "a", "category_id": "c",
        "category_group_id": "g", "payee_id": "p", "search": "rent", "uncategorized": true,
        "uncleared": false, "from": "2026-01-01", "to": "2026-01-31", "size": 25,
        "after": "cursor"});
    assert!(check_object(&full, tool("search_transactions").props).is_ok());
    assert!(query::<TransactionQuery>(full).is_ok());
    let cases: [(&str, Json); 6] = [
        (
            "list_payees",
            json!({"search": "a", "size": 3, "after": "x"}),
        ),
        (
            "list_recurring",
            json!({"status": "paused", "search": "a", "size": 3}),
        ),
        ("list_upcoming", json!({"days": 90})),
        ("list_inbox", json!({"kind": "duplicate", "size": 3})),
        ("list_mail", json!({"state": "attention", "search": "a"})),
        ("list_proposals", json!({"state": "expired", "size": 1})),
    ];
    for (name, arguments) in cases {
        assert!(check_object(&arguments, tool(name).props).is_ok(), "{name}");
        let parsed = match name {
            "list_payees" => query::<SearchPageQuery>(arguments).map(drop),
            "list_recurring" => query::<RecurringPageQuery>(arguments).map(drop),
            "list_upcoming" => query::<RecurringUpcomingQuery>(arguments).map(drop),
            "list_inbox" => query::<InboxPageQuery>(arguments).map(drop),
            "list_mail" => query::<MailPageQuery>(arguments).map(drop),
            _ => query::<ProposalPageQuery>(arguments).map(drop),
        };
        assert!(parsed.is_ok(), "{name}");
    }
}

fn transaction() -> Json {
    json!({"date": "2026-02-03", "account_id": "checking", "payee_name": "Corner Bakery",
        "category_id": null, "amount": -1250, "notes": "", "cleared": false,
        "transfer_account_id": null,
        "splits": [{"category_id": "food", "amount": -1250}]})
}

#[test]
fn tools_propose_arguments_that_pass_the_schema_are_the_proposals_body() {
    let rule = json!({"match": "any", "conditions": [{"field": "payee", "op": "is",
        "value": "p1"}], "actions": [{"field": "category", "value": "food"}]});
    let cases = [
        (
            "set_category",
            json!({"transaction_ids": ["t1", "t2"], "category_id": null}),
        ),
        ("create_rule", json!({"rule": rule})),
        ("update_rule", json!({"rule_id": "r1", "rule": rule})),
        ("delete_rule", json!({"rule_id": "r1"})),
        ("create_category", json!({"group_id": "g1", "name": "Pets"})),
        (
            "rename_category",
            json!({"category_id": "c1", "name": "Pet care"}),
        ),
        (
            "move_category",
            json!({"category_id": "c1", "group_id": "g2"}),
        ),
        (
            "set_budgeted",
            json!({"month": "2026-02", "category_id": "c1", "budgeted": 5000}),
        ),
        (
            "merge_transactions",
            json!({"transaction_id": "t1", "other_id": "t2"}),
        ),
        (
            "link_transfer",
            json!({"transaction_id": "t1", "other_id": "t2"}),
        ),
        ("accept_inbox", json!({"item_ids": ["i1"]})),
        ("create_transaction", json!({"transaction": transaction()})),
    ];
    for (kind, mut arguments) in cases {
        arguments["budget"] = json!("b1");
        arguments["note"] = json!("Seen every month");
        let name = format!("propose_{kind}");
        assert!(
            check_object(&arguments, tool(&name).props).is_ok(),
            "{name}"
        );
        let data = store_data(kind, arguments).unwrap();
        assert_eq!(data.action.kind(), kind);
        assert_eq!(data.note, "Seen every month");
    }
    let missing = json!({"transaction_ids": ["t1"]});
    assert_eq!(
        refusal("propose_set_category", missing),
        "category_id is required"
    );
    let negative = json!({"month": "2026-02", "category_id": "c1", "budgeted": -1});
    assert!(refusal("propose_set_budgeted", negative).starts_with("budgeted must be"));
}

#[test]
fn tools_outcome_keeps_house_codes_and_shows_nothing_of_a_failure() {
    let off = Outcome::from_error(&ApiError::feature_disabled("Proposals are off"));
    let expected = Outcome::Refused {
        code: "feature-disabled".into(),
        message: "Proposals are off".into(),
    };
    assert_eq!(off, expected);
    assert_eq!(
        Outcome::from_error(&ApiError::panic("boom")),
        Outcome::Failed
    );
    let mut errors = ValidationErrors::new();
    errors.add(
        "size",
        ValidationError::new("range").with_message("size is at least 1".into()),
    );
    let Outcome::Refused { code, message } = Outcome::from_error(&ApiError(errors)) else {
        panic!("a refusal");
    };
    assert_eq!(
        (code.as_str(), message.as_str()),
        ("invalid", "size: size is at least 1")
    );
    let several = Outcome::from_error(&ApiError::budget_required("name one with ?budget="));
    let Outcome::Refused { code, message } = several else {
        panic!("a refusal");
    };
    assert_eq!(code, "budget-required");
    assert!(
        message.contains("budget argument") && !message.contains('?'),
        "{message}"
    );
}

#[test]
fn tools_answer_is_an_object_refused_past_its_size() {
    let small = Outcome::answer(json!({"items": [1, 2]}));
    assert_eq!(small.as_str(), "done");
    assert_eq!(Outcome::answer(json!([1])), Outcome::Failed);
    let big = Outcome::answer(json!({"text": "x".repeat(MAX_ANSWER_BYTES)}));
    let Outcome::Refused { code, .. } = big else {
        panic!("refused");
    };
    assert_eq!(code, TOO_LARGE_CODE);
}

#[test]
fn oversized_writes_still_return_the_record_id() {
    let answer = json!({"document":{"id":"doc","text":"a".repeat(MAX_ANSWER_BYTES+1)}});
    let Outcome::Done(result) = Outcome::changed(answer) else {
        panic!("write committed")
    };
    assert_eq!(result["result_omitted"], true);
    assert_eq!(result["id"], "doc");
}

#[test]
fn every_direct_budget_change_has_a_proposal_equivalent() {
    for direct in catalog().filter(|t| t.class == Class::Write) {
        let operation = match direct.name {
            "set_transaction_category" => "set_category",
            "set_transaction_cleared" | "set_transaction_payee" => "edit_transactions",
            name => name,
        };
        let counterpart = find(&format!("propose_{operation}")).expect(direct.name);
        assert_eq!(counterpart.class, Class::Propose);
    }
}
