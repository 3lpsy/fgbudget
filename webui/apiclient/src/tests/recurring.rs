//! The recurring routes: what goes out, and what the server's answers become.
use fgbudget_webui_model::{
    BackendError, PageRequest, RecurringApi, RecurringCadence, RecurringDecideInput,
    RecurringDecision, RecurringInput, RecurringPatch, RecurringQuery, RecurringStatus,
};

use super::{Canned, now};
use crate::HttpBackend;

const FLAGS: &str = r#"{ "new": false, "price_up": true, "charged_twice": false,
  "missed": false, "not_seen": false }"#;

fn item(id: &str) -> String {
    format!(
        r#"{{ "id": "{id}", "name": "Brightline Energy", "payee_id": "payee-4",
  "payee": "Brightline Energy", "account_id": "acct-checking", "account": "Checking",
  "category_id": "cat-utilities", "category": "Utilities", "cadence": "monthly",
  "amount": -11200, "amount_low": -12600, "amount_high": -9800, "next_due": "2026-12-13",
  "last_charge_date": "2026-11-13", "last_charge_amount": -11200, "status": "active",
  "annual": -134400, "monthly": -11200, "set_aside": false, "origin": "detected",
  "charges": 1, "flags": {FLAGS} }}"#
    )
}

fn detail(id: &str) -> String {
    let changes = r#"[{ "date": "2026-11-13", "from": -9800, "to": -11200 }]"#;
    format!(r#"{{ "item": {}, "price_changes": {changes} }}"#, item(id))
}

const DUE: &str = r#"{ "item_id": "rec/1", "name": "Brightline Energy", "date": "2026-12-13",
  "amount": -11200, "category_id": "cat-utilities" }"#;

const SUGGESTION: &str = r#"{ "id": "sug-1", "payee_id": "payee-9", "payee": "Greenway Co-op",
  "account_id": "acct-credit", "account": "Credit card", "cadence": "weekly", "amount": -4600,
  "amount_low": -4600, "amount_high": -4600, "first": "2026-09-28", "last": "2026-11-11",
  "next_due": "2026-11-18", "confidence": 72, "missed_cycles": 0, "price_steps": 0,
  "annual": -239200, "monthly": -19933, "transaction_ids": ["tx-a", "tx-b"] }"#;

#[test]
fn recurring_reads_go_out_as_the_server_reads_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    wire.data(
        r#"{ "enabled": true, "monthly": -27233, "annual": -326800, "active": 5, "paused": 1,
  "cancelled": 1, "ended": 0, "flagged": 2, "due_7_count": 1, "due_7_amount": -2200,
  "due_30_count": 5, "due_30_amount": -21100, "suggestions": 3 }"#,
    )
    .data(&format!(
        r#"{{ "items": [{}], "next": "c1" }}"#,
        item("rec/1")
    ))
    .data(r#"{ "items": [], "next": null }"#)
    .data(&detail("rec/1"))
    .data(
        r#"{ "items": [{ "id": "tx-1", "date": "2026-11-13", "amount": -11200,
  "category_id": "cat-utilities" }], "next": null }"#,
    )
    .data(&format!(
        r#"{{ "enabled": true, "days": 30, "due": [{DUE}] }}"#
    ))
    .data(&format!(
        r#"{{ "enabled": true, "month": "2026-12", "categories": [
  {{ "category_id": "cat-utilities", "committed": -11200, "due": [{DUE}] }}] }}"#
    ))
    .data(&format!(r#"{{ "items": [{SUGGESTION}], "next": null }}"#));

    let summary = now(backend.recurring_summary()).unwrap();
    assert_eq!(
        (summary.monthly, summary.flagged, summary.suggestions),
        (-27_233, 2, 3)
    );
    let first = PageRequest::first(2);
    let narrowed = RecurringQuery {
        status: Some(RecurringStatus::Paused),
        search: "  lumen ".into(),
    };
    let page = now(backend.recurring_page(narrowed, first.clone())).unwrap();
    let bill = &page.items[0];
    assert!(bill.is_range() && bill.flags.price_up);
    assert_eq!(bill.flags.words(), ["Price up"]);
    let following = first.following(&page).unwrap();
    let rest = now(backend.recurring_page(RecurringQuery::default(), following)).unwrap();
    assert!(rest.items.is_empty() && rest.next.is_none());
    let found = now(backend.recurring_item("rec/1")).unwrap();
    assert_eq!(found.price_changes[0].to, -11_200);
    let charges = now(backend.recurring_charges_page("rec/1", PageRequest::first(10)));
    assert_eq!(charges.unwrap().items[0].date.to_string(), "2026-11-13");
    let upcoming = now(backend.recurring_upcoming(30)).unwrap();
    assert_eq!((upcoming.days, upcoming.due[0].amount), (30, -11_200));
    let month = now(backend.recurring_commitments("2026-12".parse().unwrap())).unwrap();
    assert_eq!(month.of("cat-utilities").unwrap().committed, -11_200);
    let open = now(backend.recurring_suggestions_page(PageRequest::first(20))).unwrap();
    assert_eq!(open.items[0].transaction_ids, ["tx-a", "tx-b"]);
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/recurring/summary?budget=b%201 [tok] -",
            "GET /api/v1/recurring/items/page?budget=b%201&status=paused&search=lumen&size=2 [tok] -",
            "GET /api/v1/recurring/items/page?budget=b%201&size=2&after=c1 [tok] -",
            "GET /api/v1/recurring/items/rec%2F1?budget=b%201 [tok] -",
            "GET /api/v1/recurring/items/rec%2F1/charges/page?budget=b%201&size=10 [tok] -",
            "GET /api/v1/recurring/upcoming?budget=b%201&days=30 [tok] -",
            "GET /api/v1/recurring/commitments/2026-12?budget=b%201 [tok] -",
            "GET /api/v1/recurring/suggestions/page?budget=b%201&size=20 [tok] -",
        ]
    );
}

#[test]
fn recurring_writes_send_only_the_fields_given() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    wire.reply(
        201,
        &format!(
            r#"{{"data":{},"errors":null,"paginator":null}}"#,
            detail("rec/1")
        ),
    )
    .data(&detail("rec/1"))
    .data("null")
    .data(
        r#"{ "done": 1, "skipped": ["sug-2"], "undo": { "suggestion_ids": ["sug-1"],
  "item_ids": ["rec-9"], "action": "confirm" }, "suggestions": 2 }"#,
    )
    .data(r#"{ "done": 1, "skipped": [], "undo": null, "suggestions": 3 }"#)
    .data(r#"{ "found": 2, "new": 1, "suggestions": 3 }"#);

    let input = RecurringInput {
        transaction_id: Some("tx-1".into()),
        cadence: Some(RecurringCadence::Monthly),
        set_aside: Some(true),
        ..RecurringInput::default()
    };
    assert_eq!(now(backend.add_recurring(input)).unwrap().item.id, "rec/1");
    let patch = RecurringPatch {
        amount_low: Some(-12_600),
        amount_high: Some(-9_800),
        status: Some(RecurringStatus::Paused),
        ..RecurringPatch::default()
    };
    now(backend.update_recurring("rec/1", patch)).unwrap();
    now(backend.delete_recurring("rec/1")).unwrap();
    let confirm = RecurringDecideInput {
        ids: vec!["sug-1".into(), "sug-2".into()],
        action: RecurringDecision::Confirm,
    };
    let decided = now(backend.decide_recurring(confirm)).unwrap();
    assert_eq!((decided.done, decided.suggestions), (1, 2));
    assert_eq!(decided.skipped, ["sug-2"]);
    let undo = decided.undo.unwrap();
    assert_eq!(undo.action, Some(RecurringDecision::Confirm));
    let back = now(backend.undo_recurring(undo)).unwrap();
    assert_eq!((back.done, back.undo, back.suggestions), (1, None, 3));
    let scan = now(backend.scan_recurring()).unwrap();
    assert_eq!((scan.found, scan.new, scan.suggestions), (2, 1, 3));
    assert_eq!(
        wire.sent(),
        [
            r#"POST /api/v1/recurring/items?budget=b%201 [tok] {"data":{"transaction_id":"tx-1","cadence":"monthly","set_aside":true}}"#,
            r#"PATCH /api/v1/recurring/items/rec%2F1?budget=b%201 [tok] {"data":{"amount_low":-12600,"amount_high":-9800,"status":"paused"}}"#,
            "DELETE /api/v1/recurring/items/rec%2F1?budget=b%201 [tok] -",
            r#"POST /api/v1/recurring/suggestions/decide?budget=b%201 [tok] {"data":{"ids":["sug-1","sug-2"],"action":"confirm"}}"#,
            r#"POST /api/v1/recurring/suggestions/undo?budget=b%201 [tok] {"data":{"suggestion_ids":["sug-1"],"item_ids":["rec-9"],"action":"confirm"}}"#,
            "POST /api/v1/recurring/scan?budget=b%201 [tok] -",
        ]
    );
}

#[test]
fn recurring_refusals_become_the_errors_the_page_acts_on() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    let off = "Recurring items are off on this server";
    let taken = "a schedule has this name";
    wire.refusal(409, "feature-disabled", off)
        .refusal(409, "feature-disabled", off)
        .refusal(403, "unauthorized", "This API key is read-only")
        .refusal(404, "exists", "Recurring item not found")
        .refusal(400, "invalid", "days is 1 to 90")
        .refusal(409, "conflict", taken);
    assert_eq!(
        now(backend.recurring_item("rec-1")).unwrap_err(),
        BackendError::FeatureDisabled
    );
    let input = RecurringInput {
        cadence: Some(RecurringCadence::Weekly),
        ..RecurringInput::default()
    };
    assert_eq!(
        now(backend.add_recurring(input)).unwrap_err(),
        BackendError::FeatureDisabled
    );
    assert_eq!(
        now(backend.scan_recurring()).unwrap_err(),
        BackendError::Forbidden
    );
    assert_eq!(
        now(backend.delete_recurring("rec-1")).unwrap_err(),
        BackendError::NotFound
    );
    assert_eq!(
        now(backend.recurring_upcoming(91)).unwrap_err(),
        BackendError::Invalid("days is 1 to 90".into())
    );
    let renamed = RecurringPatch {
        name: Some("Car insurance".into()),
        ..RecurringPatch::default()
    };
    assert_eq!(
        now(backend.update_recurring("rec-1", renamed)).unwrap_err(),
        BackendError::Conflict(taken.into())
    );
}
