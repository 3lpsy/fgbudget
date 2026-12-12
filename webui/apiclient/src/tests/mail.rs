//! The received mail routes: what goes out, and what the server's answers become.
use fgbudget_webui_model::{
    BackendError, MailApi, MailBulkAction, MailBulkInput, MailCondition, MailConditionKind,
    MailPatch, MailQuery, MailReason, MailRuleInput, MailRuleTest, MailState, MailStoreInput,
    PageRequest,
};

use super::{Canned, now};
use crate::HttpBackend;

const MESSAGE: &str = r#"{ "id": "mail/1", "received_at": "2026-11-15T18:20:00Z",
  "sender": "orders@parcelbay.example.test", "sender_name": "Parcelbay",
  "subject": "Your order has shipped", "state": "attention", "reason": "several_matches",
  "merchant": "Parcelbay", "amount": -9600, "date": "2026-11-15", "merchant_by": "pattern",
  "amount_by": "pattern", "date_by": "pattern", "attachments": 1 }"#;

fn detail() -> String {
    format!(
        r#"{{ "message": {MESSAGE}, "text": "Total: $96.00", "lines": [],
  "attachments": [{{ "index": 0, "name": "invoice.pdf", "content_type": "application/pdf",
  "size": 48213, "is_kept": true }}],
  "candidates": [{{ "transaction_id": "tx-1", "date": "2026-11-15", "amount": -9600,
  "payee": "Parcelbay", "account": "Credit card" }}], "rule_name": null,
  "is_undoable": false }}"#
    )
}

const RULE: &str = r#"{ "id": "mrule-1", "name": "Newsletters", "position": 0,
  "conditions": [{ "kind": "subject_contains", "value": "newsletter" }],
  "actions": { "ignore": true, "reader": "auto" }, "created_at": "2026-10-02T09:00:00Z",
  "updated_at": "2026-10-02T09:00:00Z" }"#;

#[test]
fn mail_reads_go_out_as_the_server_reads_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    wire.data(
        r#"{ "enabled": true, "address": "home@inbox.example.test", "account_id": null,
  "is_model_on": true, "pending": 1, "matched": 3, "created": 1, "attention": 6,
  "ignored": 3, "rules": 3 }"#,
    )
    .data(&format!(r#"{{ "items": [{MESSAGE}], "next": "c1" }}"#))
    .data(&detail())
    .data(&format!(r#"{{ "items": [{RULE}], "next": null }}"#))
    .data(r#"{ "transaction_id": "tx-1", "text": "Rain shell", "updated_at": null, "mail_id": "mail/1" }"#);

    let summary = now(backend.mail_summary()).unwrap();
    assert_eq!(
        (summary.count(MailState::Attention), summary.total()),
        (6, 14)
    );
    let query = MailQuery {
        state: Some(MailState::Attention),
        search: "  parcel ".into(),
    };
    let page = now(backend.mail_page(query, PageRequest::first(50))).unwrap();
    assert_eq!(page.items[0].reason, Some(MailReason::SeveralMatches));
    let found = now(backend.mail_message("mail/1")).unwrap();
    assert_eq!(found.candidates[0].transaction_id, "tx-1");
    let rules = now(backend.mail_rules_page(PageRequest::first(50))).unwrap();
    assert!(rules.items[0].actions.ignore);
    let details = now(backend.transaction_details("tx-1")).unwrap();
    assert_eq!(details.mail_id.as_deref(), Some("mail/1"));
    assert_eq!(
        backend.mail_attachment_href("mail/1", 0),
        "/api/v1/mail/messages/mail%2F1/attachments/0?budget=b%201"
    );
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/mail/summary?budget=b%201 [tok] -",
            "GET /api/v1/mail/page?budget=b%201&state=attention&search=parcel&size=50 [tok] -",
            "GET /api/v1/mail/messages/mail%2F1?budget=b%201 [tok] -",
            "GET /api/v1/mail/rules/page?budget=b%201&size=50 [tok] -",
            "GET /api/v1/transactions/tx-1/details?budget=b%201 [tok] -",
        ]
    );
}

#[test]
fn mail_writes_send_only_the_fields_given() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    let detail = detail();
    wire.data(&detail)
        .data(&detail)
        .data(&detail)
        .data(&detail)
        .data(r#"{ "changed": 1, "skipped": [{ "id": "mail-2", "reason": "matched" }] }"#)
        .data("null")
        .data(RULE)
        .data("null")
        .data(r#"{ "is_match": false, "conditions": [true, false] }"#)
        .data(r#"{ "transaction_id": "tx-1", "text": "", "updated_at": null, "mail_id": null }"#);

    let pasted = MailStoreInput {
        subject: "Receipt".into(),
        sender: None,
        text: "Total 9.50".into(),
    };
    now(backend.paste_mail(pasted)).unwrap();
    let patch = MailPatch {
        amount: Some(-950),
        account_id: Some(String::new()),
        ..MailPatch::default()
    };
    now(backend.update_mail("mail/1", patch)).unwrap();
    now(backend.assign_mail("mail/1", "tx-1")).unwrap();
    now(backend.create_from_mail("mail/1")).unwrap();
    let ignore = MailBulkInput {
        ids: vec!["mail-1".into(), "mail-2".into()],
        action: MailBulkAction::Ignore,
    };
    let done = now(backend.bulk_mail(ignore.clone())).unwrap();
    assert_eq!(done.changed_of(&ignore.ids), ["mail-1"]);
    now(backend.set_mail_account(Some("acct-credit".into()))).unwrap();
    let rule = MailRuleInput {
        name: "Newsletters".into(),
        conditions: vec![MailCondition {
            kind: MailConditionKind::SubjectContains,
            value: "newsletter".into(),
        }],
        ..MailRuleInput::default()
    };
    now(backend.create_mail_rule(rule.clone())).unwrap();
    now(backend.move_mail_rule("mrule-1", 2)).unwrap();
    let test = MailRuleTest {
        conditions: rule.conditions,
        message_id: "mail/1".into(),
    };
    assert_eq!(
        now(backend.test_mail_rule(test)).unwrap().conditions,
        [true, false]
    );
    now(backend.set_transaction_details("tx-1", String::new())).unwrap();
    assert_eq!(
        wire.sent(),
        [
            r#"POST /api/v1/mail?budget=b%201 [tok] {"data":{"subject":"Receipt","text":"Total 9.50"}}"#,
            r#"PATCH /api/v1/mail/messages/mail%2F1?budget=b%201 [tok] {"data":{"amount":-950,"account_id":""}}"#,
            r#"POST /api/v1/mail/messages/mail%2F1/assign?budget=b%201 [tok] {"data":{"transaction_id":"tx-1"}}"#,
            "POST /api/v1/mail/messages/mail%2F1/create?budget=b%201 [tok] -",
            r#"POST /api/v1/mail/bulk?budget=b%201 [tok] {"data":{"ids":["mail-1","mail-2"],"action":"ignore"}}"#,
            r#"PUT /api/v1/mail/settings?budget=b%201 [tok] {"data":{"account_id":"acct-credit"}}"#,
            r#"POST /api/v1/mail/rules?budget=b%201 [tok] {"data":{"name":"Newsletters","conditions":[{"kind":"subject_contains","value":"newsletter"}],"actions":{"ignore":false,"reader":"auto"}}}"#,
            r#"POST /api/v1/mail/rules/mrule-1/move?budget=b%201 [tok] {"data":{"position":2}}"#,
            r#"POST /api/v1/mail/rules/test?budget=b%201 [tok] {"data":{"conditions":[{"kind":"subject_contains","value":"newsletter"}],"message_id":"mail/1"}}"#,
            r#"PUT /api/v1/transactions/tx-1/details?budget=b%201 [tok] {"data":{"text":""}}"#,
        ]
    );
}

#[test]
fn mail_refusals_become_the_errors_the_page_acts_on() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.refusal(
        409,
        "feature-disabled",
        "Received mail is off on this server",
    )
    .refusal(
        403,
        "unauthorized",
        "Making a transaction needs a signed-in person",
    )
    .refusal(409, "conflict", "There is nothing to undo");
    assert_eq!(
        now(backend.mail_message("mail-1")).unwrap_err(),
        BackendError::FeatureDisabled
    );
    assert_eq!(
        now(backend.create_from_mail("mail-1")).unwrap_err(),
        BackendError::Forbidden
    );
    assert!(matches!(
        now(backend.undo_mail("mail-1")),
        Err(BackendError::Conflict(_))
    ));
}
