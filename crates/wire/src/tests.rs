use validator::Validate;

use crate::meta::RequestData;
use crate::{
    ApiKeyData, ApiKeyStoreData, BankLinkPutData, BankTokenData, BulkActionData, CategoryMoveData,
    CategoryUsageData, CategoryUseData, GroupMoveData, InboxCountsData, InboxData, ResolutionData,
    SyncRequestData, SyncRequestState, TopPayeeData, TransactionBulkData, TransactionQuery,
    TransactionSummaryData, TransactionSummaryQuery,
};

#[test]
fn a_mint_request_names_the_key_and_says_whether_it_may_write() {
    let parse = |body: &str| serde_json::from_str::<RequestData<ApiKeyStoreData>>(body);
    let request = parse(r#"{"data":{"name":"agent","read_only":true}}"#).unwrap();
    assert!(request.data.validate().is_ok() && request.data.read_only);
    // Leaving `read_only` out never mints a key that writes.
    assert!(parse(r#"{"data":{"name":"agent"}}"#).is_err());
    assert!(parse(r#"{"data":{"name":"agent","read_only":true,"admin":true}}"#).is_err());
    for name in ["", "   ", &"n".repeat(65), "two\nlines"] {
        let data = ApiKeyStoreData {
            name: name.to_owned(),
            read_only: true,
        };
        assert!(data.validate().is_err(), "{name:?}");
    }
}

#[test]
fn a_listed_key_has_its_frozen_shape() {
    let key = ApiKeyData {
        id: 7,
        name: "agent".to_owned(),
        prefix: "fgb_0a1b2c3d".to_owned(),
        read_only: true,
        created_at: 1_794_000_000,
        last_used_at: None,
        revoked_at: None,
    };
    assert_eq!(
        serde_json::to_string(&key).unwrap(),
        r#"{"id":7,"name":"agent","prefix":"fgb_0a1b2c3d","read_only":true,"created_at":1794000000,"last_used_at":null,"revoked_at":null}"#
    );
}

#[test]
fn wire_a_setup_token_validates_and_never_prints() {
    let token = BankTokenData {
        setup_token: "aW52ZW50ZWQtc2VjcmV0".to_owned(),
    };
    assert!(token.validate().is_ok());
    assert!(!format!("{token:?}").contains("aW52"));
    for text in ["", "  ", &"t".repeat(4097), "two\nlines"] {
        let data = BankTokenData {
            setup_token: text.to_owned(),
        };
        assert!(data.validate().is_err(), "{} characters", text.len());
    }
    let parse = |body: &str| serde_json::from_str::<BankTokenData>(body);
    assert!(parse(r#"{"setup_token":"abc","note":"x"}"#).is_err());
}

#[test]
fn wire_a_link_may_leave_its_start_out_and_a_resolution_is_tagged_by_action() {
    let link = r#"{"account_id":"checking","external_name":"Everyday Checking"}"#;
    let link: BankLinkPutData = serde_json::from_str(link).unwrap();
    assert!(link.validate().is_ok() && link.sync_start.is_none());

    let parse = |body: &str| serde_json::from_str::<ResolutionData>(body);
    let always = parse(r#"{"action":"categorize","category_id":"food","always":true}"#);
    let wanted = ResolutionData::Categorize {
        category_id: "food".to_owned(),
        always: true,
    };
    assert_eq!(always.unwrap(), wanted);
    assert_eq!(
        parse(r#"{"action":"keep_both"}"#).unwrap(),
        ResolutionData::KeepBoth
    );
    assert!(parse(r#"{"action":"shred"}"#).is_err());
    assert!(parse(r#"{"action":"categorize","category_id":"food"}"#).is_err());
    let empty = parse(r#"{"action":"split_by_receipt","splits":[]}"#).unwrap();
    assert!(empty.validate().is_err());
    let blank = parse(r#"{"action":"keep_whole","category_id":""}"#).unwrap();
    assert!(blank.validate().is_err());
}

#[test]
fn wire_the_disabled_inbox_and_a_waiting_sync_have_their_frozen_shapes() {
    let inbox = InboxData {
        enabled: false,
        counts: InboxCountsData::default(),
        items: Vec::new(),
    };
    assert_eq!(
        serde_json::to_string(&inbox).unwrap(),
        r#"{"enabled":false,"counts":{"total":0,"categorize":0,"receipts":0,"duplicates":0},"items":[]}"#
    );
    let waiting = SyncRequestData {
        state: SyncRequestState::Waiting,
        retry_after_secs: Some(840),
    };
    assert_eq!(
        serde_json::to_string(&waiting).unwrap(),
        r#"{"state":"waiting","retry_after_secs":840}"#
    );
}

#[test]
fn wire_bulk_names_its_rows_one_way_and_a_restore_writes_only_what_was_sent() {
    let parse = |body: &str| serde_json::from_str::<TransactionBulkData>(body);
    let is_valid = |body: &str| parse(body).unwrap().validate().is_ok();
    assert!(is_valid(
        r#"{"ids":["a"],"action":{"type":"set_category","category_id":null}}"#
    ));
    assert!(is_valid(
        r#"{"filter":{"uncategorized":true},"action":{"type":"delete"}}"#
    ));
    // Neither, both, and a restore that names ids as well.
    assert!(!is_valid(r#"{"action":{"type":"delete"}}"#));
    assert!(!is_valid(
        r#"{"ids":["a"],"filter":{},"action":{"type":"delete"}}"#
    ));
    assert!(!is_valid(
        r#"{"ids":["a"],"action":{"type":"restore","rows":[{"id":"a"}]}}"#
    ));
    assert!(!is_valid(r#"{"action":{"type":"restore","rows":[]}}"#));
    // A category left out is not a category taken off.
    assert!(parse(r#"{"ids":["a"],"action":{"type":"set_category"}}"#).is_err());
    assert!(parse(r#"{"ids":["a"],"action":{"type":"explode"}}"#).is_err());

    let restore = r#"{"action":{"type":"restore","rows":[
        {"id":"a","category_id":null,"cleared":true},{"id":"b","payee_id":"p"}]}}"#;
    let parsed = parse(restore).unwrap();
    assert!(parsed.validate().is_ok());
    let BulkActionData::Restore { rows } = parsed.action else {
        panic!("not a restore");
    };
    assert_eq!(
        (&rows[0].category_id, &rows[0].payee_id, rows[0].cleared),
        (&Some(None), &None, Some(true))
    );
    assert_eq!(
        (&rows[1].category_id, &rows[1].payee_id, rows[1].cleared),
        (&None, &Some(Some("p".to_owned())), None)
    );
}

#[test]
fn wire_a_move_may_leave_before_out_and_refuses_what_it_does_not_know() {
    let last: CategoryMoveData = serde_json::from_str(r#"{"group_id":"fun"}"#).unwrap();
    assert!(last.validate().is_ok() && last.before_id.is_none());
    let before = r#"{"group_id":"fun","before_id":"concerts"}"#;
    let before: CategoryMoveData = serde_json::from_str(before).unwrap();
    assert_eq!(before.before_id.as_deref(), Some("concerts"));
    let blank: CategoryMoveData =
        serde_json::from_str(r#"{"group_id":"","before_id":null}"#).unwrap();
    assert!(blank.validate().is_err());
    assert!(serde_json::from_str::<CategoryMoveData>(r#"{"before_id":"concerts"}"#).is_err());
    assert!(serde_json::from_str::<CategoryMoveData>(r#"{"group_id":"fun","at":1}"#).is_err());

    let group: GroupMoveData = serde_json::from_str("{}").unwrap();
    assert!(group.validate().is_ok() && group.before_id.is_none());
    let blank: GroupMoveData = serde_json::from_str(r#"{"before_id":""}"#).unwrap();
    assert!(blank.validate().is_err());
    assert!(serde_json::from_str::<GroupMoveData>(r#"{"group_id":"fun"}"#).is_err());
}

#[test]
fn wire_category_usage_a_top_payee_and_a_summary_have_their_frozen_shapes() {
    let usage = CategoryUsageData {
        month: "2026-11".to_owned(),
        categories: vec![CategoryUseData {
            category_id: "dining".to_owned(),
            month_count: 4,
            total_count: 131,
            declared: true,
            diverged: true,
        }],
        declared_group_ids: vec!["fun".to_owned()],
        diverged_group_ids: Vec::new(),
    };
    assert_eq!(
        serde_json::to_string(&usage).unwrap(),
        r#"{"month":"2026-11","categories":[{"category_id":"dining","month_count":4,"total_count":131,"declared":true,"diverged":true}],"declared_group_ids":["fun"],"diverged_group_ids":[]}"#
    );
    // An answer from a server before `diverged` reads as nothing diverged.
    let before = r#"{"month":"2026-11","categories":[{"category_id":"dining","month_count":4,"total_count":131,"declared":true}],"declared_group_ids":["fun"]}"#;
    let before: CategoryUsageData = serde_json::from_str(before).unwrap();
    assert!(!before.categories[0].diverged && before.diverged_group_ids.is_empty());
    let nobody = TopPayeeData {
        payee_id: None,
        payee_name: String::new(),
        count: 2,
        amount: -1250,
    };
    assert_eq!(
        serde_json::to_string(&nobody).unwrap(),
        r#"{"payee_id":null,"payee_name":"","count":2,"amount":-1250}"#
    );
    let summary = TransactionSummaryData {
        count: 131,
        amount: -845_000,
    };
    assert_eq!(
        serde_json::to_string(&summary).unwrap(),
        r#"{"count":131,"amount":-845000}"#
    );
}

#[test]
fn wire_a_summary_takes_the_lists_filters_and_not_its_paging() {
    let list = r#"{"payee_id":"market","size":20}"#;
    let list: TransactionQuery = serde_json::from_str(list).unwrap();
    assert!(list.validate().is_ok());
    assert_eq!(list.payee_id.as_deref(), Some("market"));
    let parse = |query: &str| serde_json::from_str::<TransactionSummaryQuery>(query);
    let summary = parse(r#"{"payee_id":"market","category_id":"dining","uncleared":true}"#);
    assert!(summary.unwrap().validate().is_ok());
    assert!(parse(r#"{"size":20}"#).is_err());
    assert!(parse(r#"{"after":"20261116~0~1~x"}"#).is_err());
    assert!(parse(r#"{"payee_id":""}"#).unwrap().validate().is_err());
}

#[test]
fn wire_a_category_group_narrows_the_list_and_its_summary_alike() {
    let sent = r#"{"category_group_id":"outings"}"#;
    let list: TransactionQuery = serde_json::from_str(sent).unwrap();
    assert!(list.validate().is_ok());
    assert_eq!(list.category_group_id.as_deref(), Some("outings"));
    assert_eq!(serde_json::to_string(&list).unwrap(), sent);
    let summary: TransactionSummaryQuery = serde_json::from_str(sent).unwrap();
    assert!(summary.validate().is_ok());
    assert_eq!(serde_json::to_string(&summary).unwrap(), sent);
    let blank = r#"{"category_group_id":""}"#;
    let list: TransactionQuery = serde_json::from_str(blank).unwrap();
    assert!(list.validate().is_err());
    let summary: TransactionSummaryQuery = serde_json::from_str(blank).unwrap();
    assert!(summary.validate().is_err());
    // Left out, it is not sent.
    let open = serde_json::to_string(&TransactionQuery::default()).unwrap();
    assert!(!open.contains("category_group_id"), "{open}");
}

#[test]
fn wire_an_id_is_bounded_in_characters_by_the_shared_rule() {
    use crate::validate::validate_id;

    assert!(validate_id(&"é".repeat(128)).is_ok());
    assert!(validate_id(&"é".repeat(129)).is_err());
    assert!(validate_id("a\u{7}").is_err());
}

mod proposals {
    use serde_json::{Value, json};
    use validator::Validate;

    use crate::{
        ActivityPageQuery, ProposalActionData, ProposalBulkActionData, ProposalBulkData,
        ProposalCountsData, ProposalPageQuery, ProposalState, ProposalStoreData, ProposalUndoData,
    };

    fn action(body: Value) -> Result<ProposalActionData, serde_json::Error> {
        serde_json::from_value(body)
    }

    fn is_valid(body: Value) -> bool {
        action(body.clone())
            .unwrap_or_else(|error| panic!("{body} does not parse: {error}"))
            .validate()
            .is_ok()
    }

    fn rule() -> Value {
        json!({
            "match": "all",
            "conditions": [{"field": "payee", "op": "is", "value": "cafe"}],
            "actions": [{"field": "category", "value": "dining"}],
        })
    }

    fn transaction() -> Value {
        json!({
            "date": "2026-11-03", "account_id": "checking", "payee_name": "Harbor Vet",
            "category_id": null, "amount": -4000, "notes": "", "cleared": false,
            "transfer_account_id": null, "splits": [],
        })
    }

    #[test]
    fn proposals_wire_every_action_round_trips_under_its_type() {
        let samples = [
            json!({"type": "set_category", "transaction_ids": ["tx-1", "tx-2"],
                   "category_id": "food"}),
            json!({"type": "create_rule", "rule": rule()}),
            json!({"type": "update_rule", "rule_id": "rule-1", "rule": rule()}),
            json!({"type": "delete_rule", "rule_id": "rule-1"}),
            json!({"type": "create_category", "group_id": "trips", "name": "Flights"}),
            json!({"type": "rename_category", "category_id": "flights", "name": "Air"}),
            json!({"type": "move_category", "category_id": "flights", "group_id": "home",
                   "before_id": "rent"}),
            json!({"type": "set_budgeted", "month": "2026-11", "category_id": "food",
                   "budgeted": 5000}),
            json!({"type": "merge_transactions", "transaction_id": "tx-1", "other_id": "tx-2"}),
            json!({"type": "link_transfer", "transaction_id": "tx-1", "other_id": "tx-2"}),
            json!({"type": "accept_inbox", "item_ids": ["item-1"]}),
            json!({"type": "create_transaction", "transaction": transaction()}),
        ];
        let mut kinds = Vec::new();
        for sample in samples {
            let parsed = action(sample.clone());
            let parsed = parsed.unwrap_or_else(|error| panic!("{sample}: {error}"));
            assert_eq!(parsed.kind(), sample["type"], "kind of {sample}");
            assert!(parsed.validate().is_ok(), "validity of {sample}");
            let written = serde_json::to_value(&parsed).unwrap();
            assert_eq!(written, sample, "round trip of {}", parsed.kind());
            // The text a proposal stores reads back as the same action.
            let stored = serde_json::to_string(&parsed).unwrap();
            let read: ProposalActionData = serde_json::from_str(&stored).unwrap();
            assert_eq!(read, parsed, "stored form of {}", parsed.kind());
            kinds.push(parsed.kind());
        }
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), 12, "one sample per kind: {kinds:?}");
    }

    #[test]
    fn proposals_wire_set_category_must_send_category_id_and_may_send_null() {
        let left_out = json!({"type": "set_category", "transaction_ids": ["tx-1"]});
        assert!(action(left_out).is_err(), "category_id left out");
        let null = json!({"type": "set_category", "transaction_ids": ["tx-1"],
                          "category_id": null});
        let wanted = ProposalActionData::SetCategory {
            transaction_ids: vec!["tx-1".to_owned()],
            category_id: None,
        };
        assert_eq!(action(null.clone()).unwrap(), wanted, "null takes it off");
        assert!(wanted.validate().is_ok(), "null is valid");
        // Null is written back, so the stored action still says it.
        assert_eq!(serde_json::to_value(&wanted).unwrap(), null, "null is kept");
    }

    #[test]
    fn proposals_wire_move_category_may_leave_before_id_out() {
        let last = json!({"type": "move_category", "category_id": "flights", "group_id": "home"});
        let wanted = ProposalActionData::MoveCategory {
            category_id: "flights".to_owned(),
            group_id: "home".to_owned(),
            before_id: None,
        };
        assert_eq!(action(last).unwrap(), wanted, "before_id left out");
        let null = json!({"type": "move_category", "category_id": "flights",
                          "group_id": "home", "before_id": null});
        assert_eq!(action(null).unwrap(), wanted, "before_id null");
    }

    #[test]
    fn proposals_wire_unknown_types_and_fields_are_refused() {
        let refused = [
            json!({"type": "shred"}),
            json!({"rule_id": "rule-1"}),
            json!({"type": "delete_rule", "rule_id": "rule-1", "force": true}),
            json!({"type": "delete_rule"}),
            json!({"type": "set_category", "transaction_ids": ["tx-1"], "category_id": "food",
                   "always": true}),
            json!({"type": "set_budgeted", "month": "2026-11", "category_id": "food",
                   "budgeted": "5000"}),
            json!({"type": "create_rule", "rule": {"match": "all", "conditions": [],
                   "actions": [], "stage": "pre"}}),
            json!({"type": "accept_inbox", "ids": ["item-1"]}),
            json!("set_category"),
        ];
        for body in refused {
            assert!(action(body.clone()).is_err(), "{body} was read");
        }
    }

    #[test]
    fn proposals_wire_actions_are_held_to_the_bounds_of_the_writes_they_stand_for() {
        let ids = |many: usize| vec!["tx-1".to_owned(); many];
        let filing = |ids: Vec<String>| json!({"type": "set_category", "transaction_ids": ids, "category_id": "food"});
        assert!(is_valid(filing(ids(5000))), "5000 transactions");
        assert!(!is_valid(filing(ids(5001))), "5001 transactions");
        assert!(!is_valid(filing(Vec::new())), "no transactions");
        assert!(!is_valid(filing(vec![String::new()])), "a blank id");
        let accepting = |ids: Vec<String>| json!({"type": "accept_inbox", "item_ids": ids});
        assert!(is_valid(accepting(ids(200))), "200 inbox items");
        assert!(!is_valid(accepting(ids(201))), "201 inbox items");
        assert!(!is_valid(accepting(Vec::new())), "no inbox items");

        let mut no_conditions = rule();
        no_conditions["conditions"] = json!([]);
        let mut no_account = transaction();
        no_account["account_id"] = json!("");
        let invalid = [
            json!({"type": "set_category", "transaction_ids": ["tx-1"], "category_id": ""}),
            json!({"type": "create_rule", "rule": no_conditions}),
            json!({"type": "update_rule", "rule_id": "", "rule": rule()}),
            json!({"type": "update_rule", "rule_id": "rule-1", "rule": no_conditions}),
            json!({"type": "delete_rule", "rule_id": "a\u{7}"}),
            json!({"type": "create_category", "group_id": "", "name": "Flights"}),
            json!({"type": "create_category", "group_id": "trips", "name": "  "}),
            json!({"type": "create_category", "group_id": "trips", "name": "n".repeat(65)}),
            json!({"type": "rename_category", "category_id": "flights", "name": "two\nlines"}),
            json!({"type": "rename_category", "category_id": "", "name": "Air"}),
            json!({"type": "move_category", "category_id": "flights", "group_id": ""}),
            json!({"type": "move_category", "category_id": "flights", "group_id": "home",
                   "before_id": ""}),
            json!({"type": "set_budgeted", "month": "2026-11", "category_id": "food",
                   "budgeted": -1}),
            json!({"type": "set_budgeted", "month": "2026-11", "category_id": "",
                   "budgeted": 1}),
            json!({"type": "merge_transactions", "transaction_id": "tx-1", "other_id": ""}),
            json!({"type": "link_transfer", "transaction_id": "", "other_id": "tx-2"}),
            json!({"type": "create_transaction", "transaction": no_account}),
        ];
        for body in invalid {
            assert!(!is_valid(body.clone()), "{body} passed");
        }
        let zero = json!({"type": "set_budgeted", "month": "2026-11", "category_id": "food",
                          "budgeted": 0});
        assert!(is_valid(zero), "a budgeted amount of zero");
        let longest = json!({"type": "create_category", "group_id": "trips",
                             "name": "n".repeat(64)});
        assert!(is_valid(longest), "a name of 64 characters");
    }

    #[test]
    fn proposals_wire_a_stored_proposal_bounds_its_note_and_checks_its_action() {
        let parse = |body: Value| serde_json::from_value::<ProposalStoreData>(body);
        let delete = json!({"type": "delete_rule", "rule_id": "rule-1"});
        let bare = parse(json!({ "action": delete })).unwrap();
        assert!(bare.note.is_empty() && bare.validate().is_ok(), "no note");
        let noted = |note: String| parse(json!({"action": delete, "note": note})).unwrap();
        assert!(noted("é".repeat(500)).validate().is_ok(), "500 characters");
        assert!(noted("é".repeat(501)).validate().is_err(), "501 characters");
        // The action's own rules hold inside the envelope.
        let blank = json!({"type": "rename_category", "category_id": "flights", "name": " "});
        let nested = parse(json!({ "action": blank })).unwrap();
        assert!(nested.validate().is_err(), "a blank name inside");
        assert!(parse(json!({"note": "alone"})).is_err(), "no action");
        let extra = json!({"action": delete, "note": "", "origin": "person"});
        assert!(parse(extra).is_err(), "an origin a client may not claim");
        assert!(
            parse(json!({"action": delete, "note": 5})).is_err(),
            "a note is text"
        );
    }

    #[test]
    fn proposals_wire_a_bulk_decision_names_1_to_5000_proposals_and_one_decision() {
        let parse = |body: Value| serde_json::from_value::<ProposalBulkData>(body);
        let approve = parse(json!({"ids": ["p-1", "p-2"], "action": {"type": "approve"}}));
        let approve = approve.unwrap();
        assert_eq!(approve.action, ProposalBulkActionData::Approve);
        assert!(approve.validate().is_ok(), "two proposals");
        let reject = parse(json!({"ids": ["p-1"], "action": {"type": "reject"}})).unwrap();
        assert_eq!(reject.action, ProposalBulkActionData::Reject);
        let many = |count: usize| ProposalBulkData {
            ids: vec!["p-1".to_owned(); count],
            action: ProposalBulkActionData::Reject,
            revised_at: None,
        };
        assert!(many(5000).validate().is_ok(), "5000 proposals");
        assert!(many(5001).validate().is_err(), "5001 proposals");
        assert!(many(0).validate().is_err(), "no proposals");
        let blank = parse(json!({"ids": [""], "action": {"type": "approve"}})).unwrap();
        assert!(blank.validate().is_err(), "a blank id");
        let refused = [
            json!({"ids": ["p-1"], "action": {"type": "shred"}}),
            json!({"ids": ["p-1"], "action": "approve"}),
            json!({"ids": ["p-1"]}),
            json!({"action": {"type": "approve"}}),
            json!({"ids": ["p-1"], "action": {"type": "approve"}, "force": true}),
        ];
        for body in refused {
            assert!(parse(body.clone()).is_err(), "{body} was read");
        }
    }

    #[test]
    fn proposals_wire_page_queries_take_a_state_a_size_and_a_cursor_and_nothing_else() {
        let page = |query: &str| serde_json::from_str::<ProposalPageQuery>(query);
        let pending = page(r#"{"state":"pending","size":1,"after":"0~x"}"#).unwrap();
        assert_eq!(pending.state, Some(ProposalState::Pending));
        assert!(pending.validate().is_ok(), "a pending page");
        assert!(page("{}").unwrap().validate().is_ok(), "the first page");
        assert!(page(r#"{"state":"shredded"}"#).is_err(), "an unknown state");
        assert!(
            page(r#"{"kind":"set_category"}"#).is_err(),
            "an unknown field"
        );
        assert!(page(r#"{"size":0}"#).unwrap().validate().is_err(), "size 0");
        assert!(
            page(r#"{"after":""}"#).unwrap().validate().is_err(),
            "blank cursor"
        );

        let activity = |query: &str| serde_json::from_str::<ActivityPageQuery>(query);
        let first = activity(r#"{"budget":"home","size":50}"#).unwrap();
        assert!(first.validate().is_ok(), "an activity page");
        assert!(
            activity(r#"{"state":"pending"}"#).is_err(),
            "activity has no state"
        );
        assert!(
            activity(r#"{"size":0}"#).unwrap().validate().is_err(),
            "size 0"
        );
        let long = format!(r#"{{"after":"{}"}}"#, "9".repeat(2049));
        assert!(
            activity(&long).unwrap().validate().is_err(),
            "a cursor too long"
        );
    }

    #[test]
    fn proposals_wire_states_undos_and_counts_have_their_frozen_shapes() {
        let states = [
            ProposalState::Pending,
            ProposalState::Approved,
            ProposalState::Applied,
            ProposalState::Rejected,
            ProposalState::Expired,
            ProposalState::Failed,
        ];
        for state in states {
            let written = serde_json::to_value(state).unwrap();
            assert_eq!(written, state.as_str(), "state {state:?}");
        }
        let undo = ProposalUndoData::SetBudgeted {
            month: "2026-11".to_owned(),
            category_id: "food".to_owned(),
            budgeted: 2000,
        };
        assert_eq!(
            serde_json::to_string(&undo).unwrap(),
            r#"{"type":"set_budgeted","month":"2026-11","category_id":"food","budgeted":2000}"#,
            "undo of set_budgeted"
        );
        let undo = ProposalUndoData::MoveCategory {
            category_id: "flights".to_owned(),
            group_id: "trips".to_owned(),
            before_id: None,
        };
        assert_eq!(
            serde_json::to_string(&undo).unwrap(),
            r#"{"type":"move_category","category_id":"flights","group_id":"trips","before_id":null}"#,
            "undo of move_category"
        );
        let apart = r#"{"type":"split_apart","transaction_id":"tx-1"}"#;
        let read: ProposalUndoData = serde_json::from_str(apart).unwrap();
        let wanted = ProposalUndoData::SplitApart {
            transaction_id: "tx-1".to_owned(),
        };
        assert_eq!(read, wanted, "undo of a merge");
        let counts = ProposalCountsData {
            enabled: true,
            pending: 2,
        };
        assert_eq!(
            serde_json::to_string(&counts).unwrap(),
            r#"{"enabled":true,"pending":2}"#,
            "counts"
        );
    }
}
