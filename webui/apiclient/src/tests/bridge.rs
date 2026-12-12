//! Bank connections, the inbox's answers and the optional features, against the JSON
//! `docs/internal/API.md` quotes.
use fgbudget_webui_model::{
    AccountApi, BackendError, BankLinkInput, BankRangeExportInput, BankRangeInput, BankTokenInput,
    Features, InboxApi, InboxKind, Resolution, SettingsApi, SyncRequestState, SyncState,
};

use super::{Canned, TRANSACTION, now};
use crate::HttpBackend;

const CONNECTION: &str = r#"{ "id": "conn 1", "institution": "Harbor Credit Union", "state": "ok",
  "last_sync_at": 1794799800, "message": null, "account_ids": ["acct-checking"] }"#;

fn token() -> BankTokenInput {
    BankTokenInput {
        setup_token: "setup-token".into(),
    }
}

fn created(wire: &Canned, data: &str) {
    wire.reply(
        201,
        &format!(r#"{{"data":{data},"errors":null,"paginator":null}}"#),
    );
}

#[test]
fn bridge_bank_calls_go_out_as_api_md_writes_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    wire.data(&format!(
        r#"{{ "enabled": true, "connections": [{CONNECTION}] }}"#
    ));
    let banks = now(backend.bank_connections()).unwrap();
    assert!(banks.enabled);
    assert_eq!(
        (
            banks.connections[0].state,
            banks.connections[0].last_sync_at
        ),
        (SyncState::Ok, Some(1_794_799_800))
    );
    // An older server does not count requests: nothing is said about them.
    assert_eq!(banks.connections[0].requests_left(), None);

    created(
        &wire,
        r#"{ "id": "conn 2", "institution": "Bank", "state": "ok", "last_sync_at": null,
  "message": null, "account_ids": [] }"#,
    );
    let made = now(backend.connect_bank(token())).unwrap();
    assert_eq!(
        (made.id.as_str(), made.institution.as_str()),
        ("conn 2", "Bank")
    );

    wire.data(
        r#"{ "enabled": true,
  "accounts": [{ "external_id": "ACT-1", "name": "Everyday Checking",
                 "institution": "Harbor Credit Union", "currency": "USD", "balance": 289250,
                 "account_id": "acct-checking", "sync_start": "2026-08-19" },
               { "external_id": "ACT/2", "name": "Holiday Club", "institution": null,
                 "currency": "USD", "balance": null, "account_id": null, "sync_start": null }] }"#,
    );
    let offered = now(backend.bank_accounts("conn 2")).unwrap().accounts;
    assert_eq!(offered[0].balance, Some(289_250));
    assert_eq!(offered[0].sync_start, Some("2026-08-19".parse().unwrap()));
    assert_eq!(
        (
            &offered[1].institution,
            offered[1].balance,
            &offered[1].account_id
        ),
        (&None, None, &None)
    );

    for _ in 0..5 {
        wire.data("null");
    }
    let link = |sync_start: Option<&str>| BankLinkInput {
        account_id: "acct-checking".into(),
        external_name: "Holiday Club".into(),
        sync_start: sync_start.map(|date| date.parse().unwrap()),
    };
    now(backend.link_bank_account("conn 2", "ACT/2", link(None))).unwrap();
    now(backend.link_bank_account("conn 2", "ACT/2", link(Some("2026-08-19")))).unwrap();
    now(backend.unlink_bank_account("conn 2", "ACT/2")).unwrap();
    now(backend.reconnect_bank("conn 2", token())).unwrap();
    now(backend.disconnect_bank("conn 2")).unwrap();
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/bank-connections?budget=b [-] -",
            r#"POST /api/v1/bank-connections?budget=b [-] {"data":{"setup_token":"setup-token"}}"#,
            "GET /api/v1/bank-connections/conn%202/accounts?budget=b [-] -",
            r#"PUT /api/v1/bank-connections/conn%202/links/ACT%2F2?budget=b [-] {"data":{"account_id":"acct-checking","external_name":"Holiday Club"}}"#,
            r#"PUT /api/v1/bank-connections/conn%202/links/ACT%2F2?budget=b [-] {"data":{"account_id":"acct-checking","external_name":"Holiday Club","sync_start":"2026-08-19"}}"#,
            "DELETE /api/v1/bank-connections/conn%202/links/ACT%2F2?budget=b [-] -",
            r#"POST /api/v1/bank-connections/conn%202/reconnect?budget=b [-] {"data":{"setup_token":"setup-token"}}"#,
            "DELETE /api/v1/bank-connections/conn%202?budget=b [-] -",
        ]
    );
}

const RETURNED: &str = r#"{ "account_id": "acct-checking", "reported": true, "posted": 3,
  "pending": 1, "oldest": "2026-03-05", "newest": "2026-03-07" }"#;

#[test]
fn bridge_a_range_goes_out_as_api_md_writes_it_and_its_answers_are_read() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    let (from, to) = ("2026-03-05".parse().unwrap(), "2026-03-07".parse().unwrap());
    wire.data(&format!(
        r#"{{ "from": "2026-03-05", "to": "2026-03-07",
              "accounts": [{{ "returned": {RETURNED}, "added": 1, "updated": 0, "unchanged": 2,
                              "skipped": 1,
                              "skipped_reasons": [{{ "reason": "pending", "count": 1 }}],
                              "imported": true }}],
              "transfers": 0, "duplicates": 2, "notices": ["Slow down"] }}"#
    ));
    let input = BankRangeInput {
        from,
        to,
        account_ids: Some(vec!["acct-checking".into()]),
    };
    let synced = now(backend.sync_bank_range("conn 1", input)).unwrap();
    let account = &synced.accounts[0];
    assert_eq!(
        (account.added, account.unchanged, account.skipped),
        (1, 2, 1)
    );
    assert_eq!(account.skipped_reasons[0].reason, "pending");
    assert_eq!(
        (account.returned.posted, account.returned.oldest),
        (3, Some(from))
    );
    assert_eq!((synced.duplicates, synced.notices.len()), (2, 1));

    wire.data(&format!(
        r#"{{ "from": "2026-03-05", "to": "2026-03-07", "include_pending": true,
              "accounts": [{RETURNED}], "file_name": "simplefin-2026-03-05-to-2026-03-07.csv",
              "csv": "account_id,account_name\r\nACT-1,Everyday Checking\r\n",
              "notices": [] }}"#
    ));
    let input = BankRangeExportInput {
        from,
        to,
        account_ids: None,
        include_pending: Some(true),
    };
    let export = now(backend.export_bank_range("conn 1", input)).unwrap();
    assert!(export.include_pending);
    assert_eq!(export.csv.lines().count(), 2);
    assert_eq!(export.accounts[0].pending, 1);
    assert_eq!(
        wire.sent(),
        [
            r#"POST /api/v1/bank-connections/conn%201/sync-range?budget=b [-] {"data":{"from":"2026-03-05","to":"2026-03-07","account_ids":["acct-checking"]}}"#,
            r#"POST /api/v1/bank-connections/conn%201/export-range?budget=b [-] {"data":{"from":"2026-03-05","to":"2026-03-07","include_pending":true}}"#,
        ]
    );
}

#[test]
fn bridge_a_sync_request_says_whether_it_began() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.data(r#"{ "state": "started", "retry_after_secs": null }"#)
        .data(r#"{ "state": "running", "retry_after_secs": null }"#)
        .data(r#"{ "state": "waiting", "retry_after_secs": 840 }"#);
    let states: Vec<_> = (0..3)
        .map(|_| now(backend.sync_bank()).unwrap())
        .map(|request| (request.state, request.retry_after_secs))
        .collect();
    assert_eq!(
        states,
        [
            (SyncRequestState::Started, None),
            (SyncRequestState::Running, None),
            (SyncRequestState::Waiting, Some(840)),
        ]
    );
    assert_eq!(wire.sent()[0], "POST /api/v1/bank-connections/sync [-] -");
}

#[test]
fn bridge_a_switched_off_feature_is_told_from_every_other_refusal() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.refusal(409, "feature-disabled", "Bank sync is off");
    assert_eq!(
        now(backend.sync_bank()).map(drop),
        Err(BackendError::FeatureDisabled)
    );
    wire.refusal(409, "feature-disabled", "Bank sync is off");
    assert_eq!(
        now(backend.connect_bank(token())).map(drop),
        Err(BackendError::FeatureDisabled)
    );
    wire.refusal(409, "conflict", "The budget was reset");
    assert_eq!(
        now(backend.sync_bank()).map(drop),
        Err(BackendError::Conflict("The budget was reset".into()))
    );
    // The bridge's refusals of a token: used or invalid, unreachable, and not the owner.
    wire.refusal(400, "invalid", "The setup token was used already");
    assert_eq!(
        now(backend.connect_bank(token())).map(drop),
        Err(BackendError::Invalid(
            "The setup token was used already".into()
        ))
    );
    wire.refusal(503, "unavailable", "The bank bridge did not answer");
    assert_eq!(
        now(backend.connect_bank(token())).map(drop),
        Err(BackendError::Unavailable(
            "The bank bridge did not answer".into()
        ))
    );
    wire.refusal(403, "unauthorized", "Only the owner");
    assert_eq!(
        now(backend.bank_accounts("conn-1")).map(drop),
        Err(BackendError::Forbidden)
    );
}

#[test]
fn bridge_a_server_with_everything_off_reads_as_disabled_shapes() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    wire.data(r#"{ "enabled": false, "connections": [] }"#)
        .data(r#"{ "enabled": false, "accounts": [] }"#)
        .data(
            r#"{ "enabled": false,
  "counts": { "total": 0, "categorize": 0, "receipts": 0, "duplicates": 0 }, "items": [] }"#,
        )
        .data(
            r#"{ "enabled": false, "model": null, "sure_confidence": 80, "auto_apply": false,
  "auto_apply_confidence": 90 }"#,
        )
        .data(
            r#"{ "version": "0.1.0", "dev_mode": false,
  "features": { "worker": false, "bank_sync": false, "categorizer": false,
                "auto_apply": false } }"#,
        );
    let banks = now(backend.bank_connections()).unwrap();
    assert!(!banks.enabled && banks.connections.is_empty());
    let offered = now(backend.bank_accounts("conn-1")).unwrap();
    assert!(!offered.enabled && offered.accounts.is_empty());
    let inbox = now(backend.inbox()).unwrap();
    assert!(!inbox.enabled && inbox.items.is_empty());
    let categorizer = now(backend.categorizer()).unwrap();
    assert!(!categorizer.enabled && categorizer.model.is_none());
    assert_eq!(now(backend.about()).unwrap().features, Features::default());
    // The categorizer and the version are about the server: they name no budget.
    assert_eq!(
        wire.sent()[3..],
        ["GET /api/v1/categorizer [-] -", "GET /api/v1/about [-] -",]
    );
}

#[test]
fn bridge_the_settings_answers_of_a_server_with_features_on() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.data(
        r#"{ "enabled": true, "model": "local-small", "sure_confidence": 80, "auto_apply": true,
  "auto_apply_confidence": 90 }"#,
    )
    .data(
        r#"{ "version": "0.1.0", "dev_mode": false,
  "features": { "worker": true, "bank_sync": true, "categorizer": true,
                "auto_apply": true } }"#,
    );
    let categorizer = now(backend.categorizer()).unwrap();
    assert_eq!(categorizer.model.as_deref(), Some("local-small"));
    assert!(categorizer.auto_apply);
    assert_eq!(
        (
            categorizer.sure_confidence,
            categorizer.auto_apply_confidence
        ),
        (80, 90)
    );
    let features = now(backend.about()).unwrap().features;
    assert!(features.worker && features.bank_sync && features.categorizer);
    assert!(features.auto_apply);
}

#[test]
fn bridge_inbox_answers_carry_the_counts_after_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    let imported = TRANSACTION.replace(
        r#""pending": false"#,
        r#""imported": true, "pending": true"#,
    );
    wire.data(&format!(
        r#"{{ "enabled": true,
  "counts": {{ "total": 2, "categorize": 1, "receipts": 1, "duplicates": 0 }},
  "items": [{{ "id": "inbox-1", "transaction": {imported}, "kind": "categorize",
               "suggestion": null }},
            {{ "id": "inbox-2", "transaction": {TRANSACTION}, "kind": "receipt",
               "receipt": {{ "merchant": "Parcelbay", "reference": null, "lines": [],
                            "extra": 0, "total": 1250 }} }}] }}"#
    ));
    let inbox = now(backend.inbox()).unwrap();
    assert!(inbox.enabled);
    assert!(matches!(
        inbox.items[0].kind,
        InboxKind::Categorize { suggestion: None }
    ));
    assert!(inbox.items[0].transaction.imported && inbox.items[0].transaction.pending);
    // A transaction from a server that does not say `imported` reads as entered by hand.
    assert!(!inbox.items[1].transaction.imported);
    assert!(matches!(
        &inbox.items[1].kind,
        InboxKind::Receipt { receipt } if receipt.reference.is_none()
    ));

    wire.data(r#"{ "total": 1, "categorize": 0, "receipts": 1, "duplicates": 0 }"#)
        .data(
            r#"{ "accepted": 1,
  "counts": { "total": 0, "categorize": 0, "receipts": 0, "duplicates": 0 } }"#,
        );
    let answer = Resolution::Categorize {
        category_id: "cat-dining".into(),
        always: false,
    };
    let counts = now(backend.resolve_inbox("inbox 1", answer)).unwrap();
    assert_eq!((counts.total, counts.receipts), (1, 1));
    let accepted = now(backend.accept_suggestions(vec!["inbox-2".into()])).unwrap();
    assert_eq!((accepted.accepted, accepted.counts.total), (1, 0));
    assert_eq!(
        wire.sent()[1..],
        [
            r#"POST /api/v1/inbox/inbox%201/resolution [-] {"data":{"action":"categorize","category_id":"cat-dining","always":false}}"#,
            r#"POST /api/v1/inbox/accept [-] {"data":{"ids":["inbox-2"]}}"#,
        ]
    );
}

#[test]
fn bridge_the_accounts_of_a_connection_out_of_requests_read_as_waiting() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    wire.data(r#"{ "enabled": true, "accounts": [], "waiting": true, "retry_after_secs": 5400 }"#)
        .data(r#"{ "enabled": true, "accounts": [] }"#);
    let offered = now(backend.bank_accounts("conn-1")).unwrap();
    assert!(offered.enabled && offered.accounts.is_empty());
    assert_eq!(
        (offered.waiting, offered.retry_after_secs),
        (true, Some(5400))
    );
    // A server that does not say is not waiting.
    let plain = now(backend.bank_accounts("conn-1")).unwrap();
    assert_eq!((plain.waiting, plain.retry_after_secs), (false, None));
}

#[test]
fn bridge_an_account_reads_what_its_bank_said_and_an_older_answer_reads_as_none() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    let listed = |said: &str| {
        format!(
            r#"[{{ "id": "acct-checking", "name": "Checking", "kind": "checking",
  "on_budget": true, "closed": false, "balance": 289250, "cleared_balance": 288000,
  "uncleared_count": 1, "pending_count": 0, "last_reconciled": null, "updated": "2026-11-15",
  "sync": {{ "state": "ok", "connection_id": "conn 1", "last_sync_at": 1794799800,
            "message": null{said} }} }}]"#
        )
    };
    wire.data(&listed(
        r#", "bank_balance": 289250, "bank_balance_at": 1794799800, "difference": 1250"#,
    ));
    let sync = now(backend.accounts()).unwrap().remove(0).sync;
    assert_eq!(
        (sync.bank_balance, sync.bank_balance_at, sync.difference),
        (Some(289_250), Some(1_794_799_800), Some(1_250))
    );
    wire.data(&listed(""));
    let sync = now(backend.accounts()).unwrap().remove(0).sync;
    assert_eq!(
        (sync.bank_balance, sync.bank_balance_at, sync.difference),
        (None, None, None)
    );
}
