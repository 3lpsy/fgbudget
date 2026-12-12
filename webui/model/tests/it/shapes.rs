//! The JSON the API carries, frozen: `docs/internal/API.md` quotes these shapes.
use fgbudget_webui_model::{
    About, Accepted, AccountApi, BankConnection, BankConnections, BankLinkInput, Categorizer,
    CategoryMove, CategoryUsage, Features, GroupMove, Inbox, InboxApi, InboxItem, InboxKindName,
    MergeCandidates, MergeInput, MergeSource, MonthCategoryPatch, MoveMoney, Page, PageApi,
    PageRequest, Proposal, ProposalAction, ProposalApi, ProposalBulkAction, ProposalBulkDone,
    ProposalBulkInput, ProposalCounts, ProposalDecision, ProposalInput, ProposalOrigin,
    ProposalSkipReason, ProposalState, ProposalUndo, ProviderAccountPage, ProviderAccounts,
    Resolution, ServerStatus, SettingsApi, SplitApart, SplitInput, SyncRequest, SyncRequestState,
    TopPayee, Transaction, TransactionApi, TransactionQuery, TransactionSummary,
};
use fgbudget_webui_model_fixture::FixtureBackend;
use serde_json::{Value, json};
use std::task::{Context, Poll, Waker};

fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

#[test]
fn a_transaction_travels_with_these_fields() {
    let backend = FixtureBackend::default();
    let inbox = now(backend.inbox()).unwrap();
    let item: &InboxItem = &inbox.items[0];
    let expected = json!({
        "id": "inbox-1",
        "kind": "categorize",
        "transaction": {
            "id": "tx-harbor", "date": "2026-11-14",
            "account_id": "acct-credit", "account_name": "Credit card",
            "payee_id": item.transaction.payee_id, "payee_name": "Harbor Hardware",
            "category_id": null, "category_name": null,
            "amount": -3500, "notes": "", "cleared": true, "reconciled": false, "imported": true,
            "pending": false,
            "transfer_account_id": null, "transfer_account_name": null,
            "splits": [], "needs_category": true, "mail_id": "mail-harbor"
        },
        "suggestion": {
            "category_id": "cat-household", "category_name": "Household",
            "confidence": "high", "reason": "9 of the last 10"
        }
    });
    assert_eq!(serde_json::to_value(item).unwrap(), expected);
    let back: InboxItem = serde_json::from_value(expected).unwrap();
    assert_eq!(&back, item);
}

#[test]
fn requests_travel_with_these_fields() {
    let patch = MonthCategoryPatch {
        budgeted: Some(95_000),
        carryover: None,
    };
    assert_eq!(
        serde_json::to_value(patch).unwrap(),
        json!({ "budgeted": 95000 })
    );
    let cover = MoveMoney {
        from_category_id: None,
        to_category_id: Some("cat-dining".into()),
        amount: 6_000,
    };
    assert_eq!(
        serde_json::to_value(cover).unwrap(),
        json!({ "from_category_id": null, "to_category_id": "cat-dining", "amount": 6000 })
    );
    let accept = Resolution::Categorize {
        category_id: "cat-household".into(),
        always: true,
    };
    assert_eq!(
        serde_json::to_value(accept).unwrap(),
        json!({ "action": "categorize", "category_id": "cat-household", "always": true })
    );
    let split = Resolution::SplitByReceipt {
        splits: vec![SplitInput {
            category_id: Some("cat-pets".into()),
            amount: -4_364,
            notes: "Dog food".into(),
        }],
    };
    assert_eq!(
        serde_json::to_value(split).unwrap(),
        json!({ "action": "split_by_receipt", "splits": [{ "category_id": "cat-pets", "amount": -4364, "notes": "Dog food" }] })
    );
    assert_eq!(
        serde_json::to_value(Resolution::Merge).unwrap(),
        json!({ "action": "merge" })
    );
    let query = TransactionQuery {
        account_id: Some("acct-credit".into()),
        uncategorized: true,
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(query).unwrap(),
        json!({ "account_id": "acct-credit", "uncategorized": true })
    );
    assert_eq!(
        serde_json::to_value(TransactionQuery::default()).unwrap(),
        Value::Object(Default::default())
    );
}

#[test]
fn shapes_bank_connections_and_their_accounts_travel_with_these_fields() {
    let backend = FixtureBackend::default();
    let banks = now(backend.bank_connections()).unwrap();
    let expected = json!({
        "enabled": true,
        "connections": [
            { "id": "conn-meridian", "institution": "Kestrel Card, Meridian Bank",
              "institutions": [
                  { "name": "Kestrel Card", "domain": null, "account_count": 1 },
                  { "name": "Meridian Bank", "domain": "meridian.example.test",
                    "account_count": 1 }],
              "state": "ok",
              "last_sync_at": banks.connections[0].last_sync_at, "message": null,
              "account_ids": ["acct-checking", "acct-credit"],
              "requests_used": 4, "requests_limit": 20,
              "request_frees_at": banks.connections[0].request_frees_at },
            { "id": "conn-harborview", "institution": "Harborview Savings",
              "institutions": [
                  { "name": "Harborview Savings", "domain": null, "account_count": 1 }],
              "state": "needs_reconnect", "last_sync_at": banks.connections[1].last_sync_at,
              "message": "Bank sign-in expired", "account_ids": ["acct-savings"],
              "requests_used": 0, "requests_limit": 20, "request_frees_at": null }
        ]
    });
    assert_eq!(serde_json::to_value(&banks).unwrap(), expected);
    let back: BankConnections = serde_json::from_value(expected).unwrap();
    assert_eq!(back, banks);

    let offered = now(backend.bank_accounts("conn-harborview")).unwrap();
    let expected = json!({
        "enabled": true,
        "accounts": [{ "external_id": "HAR-1", "name": "High Yield Savings",
                       "institution": "Harborview Savings", "institution_domain": null,
                       "currency": "USD", "balance": null,
                       "account_id": "acct-savings", "sync_start": "2026-08-18" }],
        "waiting": false, "retry_after_secs": null
    });
    assert_eq!(serde_json::to_value(&offered).unwrap(), expected);
    let back: ProviderAccounts = serde_json::from_value(expected).unwrap();
    assert_eq!(back, offered);
}

#[test]
fn shapes_a_link_leaves_out_an_unset_start_and_a_sync_request_says_its_state() {
    let mut link = BankLinkInput {
        account_id: "acct-checking".into(),
        external_name: "Everyday Checking".into(),
        sync_start: None,
    };
    assert_eq!(
        serde_json::to_value(&link).unwrap(),
        json!({ "account_id": "acct-checking", "external_name": "Everyday Checking" })
    );
    link.sync_start = Some("2026-08-19".parse().unwrap());
    assert_eq!(
        serde_json::to_value(&link).unwrap(),
        json!({ "account_id": "acct-checking", "external_name": "Everyday Checking",
                "sync_start": "2026-08-19" })
    );
    let waiting: SyncRequest =
        serde_json::from_value(json!({ "state": "waiting", "retry_after_secs": 840 })).unwrap();
    assert_eq!(
        (waiting.state, waiting.retry_after_secs),
        (SyncRequestState::Waiting, Some(840))
    );
    for (word, state) in [
        ("started", SyncRequestState::Started),
        ("running", SyncRequestState::Running),
    ] {
        let request: SyncRequest =
            serde_json::from_value(json!({ "state": word, "retry_after_secs": null })).unwrap();
        assert_eq!((request.state, request.retry_after_secs), (state, None));
    }
}

#[test]
fn shapes_the_optional_features_travel_with_these_fields() {
    let backend = FixtureBackend::without_features();
    assert_eq!(
        serde_json::to_value(now(backend.inbox()).unwrap()).unwrap(),
        json!({ "enabled": false,
                "counts": { "total": 0, "categorize": 0, "receipts": 0, "duplicates": 0 },
                "items": [] })
    );
    assert_eq!(
        serde_json::to_value(now(backend.categorizer()).unwrap()).unwrap(),
        json!({ "enabled": false, "model": null, "sure_confidence": 80, "auto_apply": false,
                "auto_apply_confidence": 90 })
    );
    let categorizer: Categorizer = serde_json::from_value(json!({
        "enabled": true, "model": "local-small", "sure_confidence": 80, "auto_apply": false,
        "auto_apply_confidence": 90
    }))
    .unwrap();
    assert_eq!(categorizer.model.as_deref(), Some("local-small"));
    // An answer from before the features existed reads as all of them off, and one naming a
    // retired switch still reads.
    let old: About = serde_json::from_value(json!({ "version": "0.1.0" })).unwrap();
    assert_eq!(old.features, Features::default());
    let about: About = serde_json::from_value(json!({
        "version": "0.1.0", "dev_mode": false,
        "features": { "worker": true, "bank_sync": true, "categorizer": false,
                      "auto_apply": false, "receipts": true }
    }))
    .unwrap();
    assert!(about.features.worker && about.features.bank_sync);
    assert!(!about.features.categorizer && !about.features.auto_apply);
    // The switches, the locale and the view bounds added later default to what was built in.
    assert!(!about.features.backups && !about.features.tracing && !about.features.rum);
    assert!(!about.features.proposals);
    let newer: About = serde_json::from_value(json!({
        "version": "0.1.0",
        "features": { "worker": false, "bank_sync": false, "categorizer": false,
                      "auto_apply": false, "receipts": false, "backups": false,
                      "tracing": false, "rum": false, "proposals": true }
    }))
    .unwrap();
    assert!(newer.features.proposals);
    assert_eq!((about.locale.clone(), about.views), Default::default());
    assert_eq!(about.locale.currency_symbol, "$");
    assert_eq!(
        (about.locale.decimal_places, about.views.months_ahead),
        (2, 24)
    );
}

#[test]
fn shapes_about_locale_and_status_budget_jobs_read_as_the_server_writes_them() {
    let about: About = serde_json::from_value(json!({
        "version": "0.1.0", "dev_mode": false,
        "features": { "worker": true, "bank_sync": true, "categorizer": false,
                      "auto_apply": false, "receipts": true, "backups": true,
                      "tracing": false, "rum": true },
        "locale": { "currency": "EUR", "currency_symbol": "€", "decimal_places": 2,
                    "number_format": "dot-comma", "first_day_of_week": 1,
                    "date_format": "dd.MM.yyyy" },
        "views": { "months_ahead": 12, "average_months": 3, "report_max_months": 36 }
    }))
    .unwrap();
    assert!(about.features.backups && about.features.rum && !about.features.tracing);
    assert_eq!(about.locale.number_format, "dot-comma");
    assert_eq!(about.locale.first_day_of_week, 1);
    assert_eq!(about.views.report_max_months, 36);

    // A status from before the per-budget jobs existed still reads.
    let old: ServerStatus = serde_json::from_value(json!({
        "worker_enabled": true, "bank_sync_enabled": false, "receipt_inbox_enabled": false,
        "ai_categorization_enabled": false, "ai_model": null, "tracing_enabled": false,
        "rum_enabled": false, "jobs": []
    }))
    .unwrap();
    assert!(old.budgets.is_empty() && old.uptime_secs == 0 && old.log_buffer.events == 0);
    let status: ServerStatus = serde_json::from_value(json!({
        "worker_enabled": true, "bank_sync_enabled": true,
        "ai_categorization_enabled": false, "ai_model": null, "tracing_enabled": false,
        "rum_enabled": false, "jobs": [],
        "budgets": [{ "budget_id": "budget-home", "running": true, "jobs": [
            { "name": "bank-sync", "last_run_at": 1763290000, "last_ok": false,
              "next_run_at": null }] }],
        "open_budgets": 2, "open_budget_capacity": 16, "uptime_secs": 90,
        "log_buffer": { "events": 12, "bytes": 4096 }
    }))
    .unwrap();
    let [budget] = status.budgets.as_slice() else {
        panic!("one budget, got {status:?}");
    };
    assert!(budget.running && budget.jobs[0].last_ok == Some(false));
    assert_eq!((status.open_budgets, status.open_budget_capacity), (2, 16));
    assert_eq!((status.uptime_secs, status.log_buffer.bytes), (90, 4096));
}

#[test]
fn shapes_inbox_answers_carry_counts_and_older_transactions_still_parse() {
    let accepted: Accepted = serde_json::from_value(json!({
        "accepted": 2,
        "counts": { "total": 5, "categorize": 2, "receipts": 2, "duplicates": 1 }
    }))
    .unwrap();
    assert_eq!((accepted.accepted, accepted.counts.total), (2, 5));
    let backend = FixtureBackend::default();
    let inbox: Inbox = now(backend.inbox()).unwrap();
    assert!(inbox.enabled);
    let mut value = serde_json::to_value(&inbox.items[0].transaction).unwrap();
    // A transaction written before `imported` existed.
    value.as_object_mut().unwrap().remove("imported");
    let old: Transaction = serde_json::from_value(value).unwrap();
    assert!(!old.imported);
    let receipt = json!({ "merchant": "Parcelbay", "reference": null, "lines": [], "extra": 0,
                          "total": 0 });
    let parsed: fgbudget_webui_model::Receipt = serde_json::from_value(receipt).unwrap();
    assert_eq!(parsed.reference, None);
}

#[test]
fn shapes_a_cursor_page_is_items_and_next_and_its_request_is_size_and_after() {
    let backend = FixtureBackend::default();
    let first = PageRequest::first(1);
    let banks = now(backend.bank_connections_page(first.clone())).unwrap();
    let expected = json!({
        "items": [{ "id": "conn-meridian", "institution": "Kestrel Card, Meridian Bank",
                    "institutions": [
                        { "name": "Kestrel Card", "domain": null, "account_count": 1 },
                        { "name": "Meridian Bank", "domain": "meridian.example.test",
                          "account_count": 1 }],
                    "state": "ok",
                    "last_sync_at": banks.items[0].last_sync_at, "message": null,
                    "account_ids": ["acct-checking", "acct-credit"],
                    "requests_used": 4, "requests_limit": 20,
                    "request_frees_at": banks.items[0].request_frees_at }],
        "next": "conn-meridian"
    });
    assert_eq!(serde_json::to_value(&banks).unwrap(), expected);
    let back: Page<BankConnection> = serde_json::from_value(expected).unwrap();
    assert_eq!(back, banks);
    let last = now(backend.bank_connections_page(first.following(&banks).unwrap())).unwrap();
    assert_eq!(serde_json::to_value(&last).unwrap()["next"], json!(null));
    assert_eq!(first.following(&last), None);

    assert_eq!(serde_json::to_value(&first).unwrap(), json!({ "size": 1 }));
    let asked = PageRequest {
        size: None,
        after: Some("conn-meridian".into()),
    };
    assert_eq!(
        serde_json::to_value(&asked).unwrap(),
        json!({ "after": "conn-meridian" })
    );
    assert_eq!(
        serde_json::to_value(InboxKindName::Duplicate).unwrap(),
        json!("duplicate")
    );

    let offered = now(backend.bank_accounts_page("conn-harborview", first)).unwrap();
    let expected = json!({
        "enabled": true, "waiting": false, "retry_after_secs": null,
        "items": [{ "external_id": "HAR-1", "name": "High Yield Savings",
                    "institution": "Harborview Savings", "institution_domain": null,
                    "currency": "USD", "balance": null,
                    "account_id": "acct-savings", "sync_start": "2026-08-18" }],
        "next": null
    });
    assert_eq!(serde_json::to_value(&offered).unwrap(), expected);
    let back: ProviderAccountPage = serde_json::from_value(expected).unwrap();
    assert_eq!(back, offered);
}

#[test]
fn shapes_merges_travel_with_these_fields() {
    let backend = FixtureBackend::default();
    let found = now(backend.merge_candidates("tx-saffron-entered")).unwrap();
    let bank = serde_json::to_value(&found.items[0].transaction).unwrap();
    // Never merged: the mark is left out, not null.
    assert!(bank.get("merged").is_none());
    let expected = json!({
        "transaction": bank, "source": "bank", "score": 100,
        "amount_off": 0, "days_apart": 0, "counterpart": false, "link": "merge"
    });
    assert_eq!(serde_json::to_value(&found.items[0]).unwrap(), expected);
    let back: MergeCandidates = serde_json::from_value(json!({ "items": [expected] })).unwrap();
    assert_eq!(back.items[0], found.items[0]);
    for (word, source) in [
        ("bank", MergeSource::Bank),
        ("phone", MergeSource::Phone),
        ("manual", MergeSource::Manual),
    ] {
        assert_eq!(serde_json::to_value(source).unwrap(), json!(word));
    }
    let input = MergeInput {
        other_id: "tx-saffron-bank".into(),
    };
    assert_eq!(
        serde_json::to_value(input).unwrap(),
        json!({ "other_id": "tx-saffron-bank" })
    );

    let merged = now(backend.merge_transactions("tx-saffron-entered", "tx-saffron-bank")).unwrap();
    let value = serde_json::to_value(&merged).unwrap();
    assert_eq!(
        value["merged"],
        json!({ "count": 1, "can_split": true, "kind": "merge" })
    );
    let back: Transaction = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(back, merged);

    let apart = now(backend.split_apart("tx-saffron-entered")).unwrap();
    let value = serde_json::to_value(&apart).unwrap();
    let keys: Vec<&String> = value.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["kept", "restored"]);
    assert_eq!(value["restored"]["id"], "tx-saffron-bank");
    // The kept one was deleted since the merge.
    let gone: SplitApart =
        serde_json::from_value(json!({ "kept": null, "restored": value["restored"] })).unwrap();
    assert_eq!((gone.kept, gone.restored), (None, apart.restored));
}

#[test]
fn the_categories_page_asks_and_hears_these_shapes() {
    let to = CategoryMove {
        group_id: "group-fun".into(),
        before_id: None,
    };
    assert_eq!(
        serde_json::to_value(to).unwrap(),
        json!({ "group_id": "group-fun", "before_id": null })
    );
    let before = GroupMove {
        before_id: Some("group-bills".into()),
    };
    assert_eq!(
        serde_json::to_value(before).unwrap(),
        json!({ "before_id": "group-bills" })
    );
    let query = TransactionQuery {
        category_id: Some("cat-pets".into()),
        payee_id: Some("payee-3".into()),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(query).unwrap(),
        json!({ "category_id": "cat-pets", "payee_id": "payee-3" })
    );
    let query = TransactionQuery {
        category_group_id: Some("group-bills".into()),
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_value(query).unwrap(),
        json!({ "category_group_id": "group-bills" })
    );
    let usage: CategoryUsage = serde_json::from_value(json!({
        "month": "2026-11",
        "categories": [
            { "category_id": "cat-rent", "month_count": 1, "total_count": 6, "declared": true }
        ],
        "declared_group_ids": ["group-bills"]
    }))
    .unwrap();
    assert_eq!(usage.of("cat-rent").map(|used| used.total_count), Some(6));
    assert!(usage.is_declared_group("group-bills"));
    let payee: TopPayee = serde_json::from_value(
        json!({ "payee_id": null, "payee_name": "", "count": 2, "amount": -4100 }),
    )
    .unwrap();
    assert_eq!(
        (payee.payee_id, payee.count, payee.amount),
        (None, 2, -4100)
    );
    let summary: TransactionSummary =
        serde_json::from_value(json!({ "count": 12, "amount": -87000 })).unwrap();
    assert_eq!((summary.count, summary.amount), (12, -87_000));
}

#[test]
fn shapes_a_proposal_travels_with_these_fields() {
    let backend = FixtureBackend::default();
    let proposal = now(backend.proposal("prop-2")).unwrap();
    let expected = json!({
        "id": "prop-2", "kind": "set_budgeted", "origin": "mcp", "origin_ref": "budget-tools",
        "proposed_by": "Sam", "note": "Dining out has run over three months in a row.",
        "action": { "type": "set_budgeted", "month": "2026-11", "category_id": "cat-dining",
                    "budgeted": 30000 },
        "preview": {
            "summary": "Change what Dining out is budgeted in November 2026",
            "affected": 1, "skipped": 0,
            "rows": [{ "id": "cat-dining", "label": "Dining out", "date": "2026-11",
                       "account": null, "amount": null, "field": "Budgeted",
                       "before": null, "after": null,
                       "before_amount": 24000, "after_amount": 30000, "skipped": null }],
            "more": 0
        },
        "state": "pending", "reason": null,
        "created_at": proposal.created_at, "revised_at": null,
        "expires_at": proposal.created_at + 14 * 86_400,
        "decided_at": null, "decided_by": null, "undo": null
    });
    assert_eq!(serde_json::to_value(&proposal).unwrap(), expected);
    let back: Proposal = serde_json::from_value(expected).unwrap();
    assert_eq!(back, proposal);

    // A transaction's row, a skipped one, and the answer to a decision with its undo.
    let decision: ProposalDecision = serde_json::from_value(json!({
        "proposal": {
            "id": "p1", "kind": "set_category", "origin": "api_key", "origin_ref": "7",
            "proposed_by": null, "note": "",
            "action": { "type": "set_category", "transaction_ids": ["t1", "t2"],
                        "category_id": null },
            "preview": { "summary": "Remove the category from 1 transaction", "affected": 1,
                "skipped": 1, "more": 0, "rows": [
                { "id": "t1", "label": "Lantern Cafe", "date": "2026-11-14",
                  "account": "Checking", "amount": -1250, "field": "Category",
                  "before": "Food", "after": null, "before_amount": null,
                  "after_amount": null, "skipped": null },
                { "id": "t2", "label": "", "date": null, "account": null, "amount": null,
                  "field": "", "before": null, "after": null, "before_amount": null,
                  "after_amount": null, "skipped": "not_found" }] },
            "state": "applied", "reason": null, "created_at": 1794700000,
            "revised_at": 1794700100, "expires_at": 1795909600, "decided_at": 1794700200,
            "decided_by": "Ada",
            "undo": { "type": "restore_transactions", "rows": [
                { "id": "t1", "category_id": "c1", "payee_id": "p9", "cleared": false }] }
        },
        "pending": 3
    }))
    .unwrap();
    assert_eq!(
        (decision.pending, decision.proposal.state),
        (3, ProposalState::Applied)
    );
    assert_eq!(decision.proposal.origin, ProposalOrigin::ApiKey);
    assert_eq!(
        decision.proposal.preview.rows[1].skipped.as_deref(),
        Some("not_found")
    );
    assert!(matches!(
        decision.proposal.undo,
        Some(ProposalUndo::RestoreTransactions { ref rows }) if rows[0].id == "t1"
    ));
    for state in [
        "pending", "approved", "applied", "rejected", "expired", "failed",
    ] {
        let read: ProposalState = serde_json::from_value(json!(state)).unwrap();
        assert_eq!(read.as_str(), state);
    }
    for origin in ["person", "api_key", "assistant", "mcp", "mail", "reference"] {
        assert!(
            serde_json::from_value::<ProposalOrigin>(json!(origin)).is_ok(),
            "{origin}"
        );
    }
}

#[test]
fn shapes_proposal_requests_counts_and_undos_travel_with_these_fields() {
    let rule = json!({ "match": "all",
        "conditions": [{ "field": "payee", "op": "is", "value": "p1" }],
        "actions": [{ "field": "category", "value": "c1" }] });
    let transaction = json!({ "date": "2026-11-14", "account_id": "a1",
        "payee_name": "Lantern Cafe", "category_id": null, "amount": -1250, "notes": "",
        "cleared": false, "transfer_account_id": null, "splits": [] });
    // Every action, as `POST /proposals` reads it: a removed category is sent as null.
    let actions = [
        json!({ "type": "set_category", "transaction_ids": ["t1"], "category_id": null }),
        json!({ "type": "create_rule", "rule": rule }),
        json!({ "type": "update_rule", "rule_id": "r1", "rule": rule }),
        json!({ "type": "delete_rule", "rule_id": "r1" }),
        json!({ "type": "create_category", "group_id": "g1", "name": "Garden" }),
        json!({ "type": "rename_category", "category_id": "c1", "name": "Garden" }),
        json!({ "type": "move_category", "category_id": "c1", "group_id": "g1",
                "before_id": null }),
        json!({ "type": "set_budgeted", "month": "2026-11", "category_id": "c1",
                "budgeted": 30000 }),
        json!({ "type": "merge_transactions", "transaction_id": "t1", "other_id": "t2" }),
        json!({ "type": "link_transfer", "transaction_id": "t1", "other_id": "t2" }),
        json!({ "type": "accept_inbox", "item_ids": ["i1"] }),
        json!({ "type": "create_transaction", "transaction": transaction }),
    ];
    for wire in actions {
        let action: ProposalAction = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(action.kind(), wire["type"]);
        let input = ProposalInput {
            action,
            note: "Why".into(),
        };
        assert_eq!(
            serde_json::to_value(&input).unwrap(),
            json!({ "action": wire, "note": "Why" })
        );
    }
    let undos = [
        json!({ "type": "restore_transactions", "rows": [
            { "id": "t1", "category_id": null, "payee_id": null, "cleared": true }] }),
        json!({ "type": "split_apart", "transaction_id": "t1" }),
        json!({ "type": "delete_transaction", "transaction_id": "t1" }),
        json!({ "type": "delete_rule", "rule_id": "r1" }),
        json!({ "type": "restore_rule", "rule_id": "r1", "rule": rule }),
        json!({ "type": "create_rule", "rule": rule }),
        json!({ "type": "delete_category", "category_id": "c1" }),
        json!({ "type": "rename_category", "category_id": "c1", "name": "Pets" }),
        json!({ "type": "move_category", "category_id": "c1", "group_id": "g1",
                "before_id": "c2" }),
        json!({ "type": "set_budgeted", "month": "2026-11", "category_id": "c1",
                "budgeted": 25000 }),
    ];
    for wire in undos {
        let undo: ProposalUndo = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(&undo).unwrap(), wire);
    }
    let mut bulk = ProposalBulkInput {
        ids: vec!["p1".into(), "p2".into()],
        action: ProposalBulkAction::Approve,
        revised_at: None,
    };
    assert_eq!(
        serde_json::to_value(&bulk).unwrap(),
        json!({ "ids": ["p1", "p2"], "action": { "type": "approve" } })
    );
    // Only a revised preview is named; p1 was shown as never revised.
    bulk.revised_at = Some([("p2".to_owned(), 1_794_700_100)].into());
    assert_eq!(
        serde_json::to_value(&bulk).unwrap()["revised_at"],
        json!({ "p2": 1_794_700_100 })
    );
    assert_eq!(
        serde_json::to_value(ProposalBulkAction::Reject).unwrap(),
        json!({ "type": "reject" })
    );
    let done: ProposalBulkDone = serde_json::from_value(json!({
        "applied": 1,
        "skipped": [{ "id": "p2", "reason": "stale" }, { "id": "p3", "reason": "not_found" },
                    { "id": "p4", "reason": "not_pending" }, { "id": "p5", "reason": "failed" }],
        "undo": [{ "type": "delete_rule", "rule_id": "r9" }],
        "pending": 2
    }))
    .unwrap();
    assert_eq!((done.applied, done.pending, done.undo.len()), (1, 2, 1));
    let reasons: Vec<_> = done.skipped.iter().map(|row| row.reason).collect();
    assert_eq!(
        reasons,
        [
            ProposalSkipReason::Stale,
            ProposalSkipReason::NotFound,
            ProposalSkipReason::NotPending,
            ProposalSkipReason::Failed
        ]
    );
    let counts: ProposalCounts =
        serde_json::from_value(json!({ "enabled": true, "pending": 4 })).unwrap();
    assert_eq!((counts.enabled, counts.pending), (true, 4));
    let off = now(FixtureBackend::without_features().proposal_counts()).unwrap();
    assert_eq!(
        serde_json::to_value(off).unwrap(),
        json!({ "enabled": false, "pending": 0 })
    );
}
