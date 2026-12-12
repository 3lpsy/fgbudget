//! The proposal routes: what goes out, and what the documented answers become.
use std::collections::BTreeMap;

use fgbudget_webui_model::{
    BackendError, PageRequest, ProposalAction, ProposalApi, ProposalBulkAction, ProposalBulkInput,
    ProposalInput, ProposalSkipReason, ProposalState, ProposalUndo,
};

use super::{Canned, now};
use crate::HttpBackend;

fn proposal(id: &str, state: &str, undo: &str) -> String {
    format!(
        r#"{{ "id": "{id}", "kind": "rename_category", "origin": "assistant",
  "origin_ref": "chat-41", "proposed_by": "Sam", "note": "Shorter",
  "action": {{ "type": "rename_category", "category_id": "cat-pets", "name": "Pets and vet" }},
  "preview": {{ "summary": "Rename a category", "affected": 1, "skipped": 0, "more": 0,
    "rows": [{{ "id": "cat-pets", "label": "Pets", "date": null, "account": null,
      "amount": null, "field": "Name", "before": "Pets", "after": "Pets and vet",
      "before_amount": null, "after_amount": null, "skipped": null }}] }},
  "state": "{state}", "reason": null, "created_at": 1794700000, "revised_at": null,
  "expires_at": 1795909600, "decided_at": null, "decided_by": null, "undo": {undo} }}"#
    )
}

#[test]
fn proposals_routes_go_out_as_the_server_reads_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    let waiting = proposal("p/1", "pending", "null");
    wire.data(&format!(r#"{{ "items": [{waiting}], "next": "9~p1" }}"#))
        .data(r#"{ "items": [], "next": null }"#)
        .data(r#"{ "enabled": true, "pending": 4 }"#)
        .data(&waiting);
    let first = PageRequest::first(2);
    let page = now(backend.proposal_page(Some(ProposalState::Pending), first.clone())).unwrap();
    assert_eq!(
        page.items[0].preview.rows[0].after.as_deref(),
        Some("Pets and vet")
    );
    let following = first.following(&page).unwrap();
    assert!(
        now(backend.proposal_page(None, following))
            .unwrap()
            .items
            .is_empty()
    );
    let counts = now(backend.proposal_counts()).unwrap();
    assert_eq!((counts.enabled, counts.pending), (true, 4));
    assert!(now(backend.proposal("p/1")).unwrap().is_pending());

    wire.reply(
        201,
        &format!(r#"{{"data":{waiting},"errors":null,"paginator":null}}"#),
    );
    let input = ProposalInput {
        action: ProposalAction::RenameCategory {
            category_id: "cat-pets".into(),
            name: "Pets and vet".into(),
        },
        note: "Shorter".into(),
    };
    assert_eq!(
        now(backend.propose(input)).unwrap().proposer(),
        "Assistant, for Sam"
    );

    let undo = r#"{ "type": "rename_category", "category_id": "cat-pets", "name": "Pets" }"#;
    let applied = proposal("p/1", "applied", undo);
    wire.data(&format!(r#"{{ "proposal": {applied}, "pending": 3 }}"#));
    let done = now(backend.approve_proposal("p/1", Some(1794700100))).unwrap();
    assert_eq!(done.pending, 3);
    assert!(matches!(
        done.proposal.undo,
        Some(ProposalUndo::RenameCategory { ref name, .. }) if name == "Pets"
    ));
    let rejected = proposal("p/1", "rejected", "null");
    wire.data(&format!(r#"{{ "proposal": {rejected}, "pending": 2 }}"#));
    assert_eq!(now(backend.reject_proposal("p/1")).unwrap().pending, 2);

    wire.data(
        r#"{ "applied": 1, "skipped": [{ "id": "p2", "reason": "stale" }],
  "undo": [{ "type": "delete_rule", "rule_id": "r9" }], "pending": 1 }"#,
    );
    let bulk = ProposalBulkInput {
        ids: vec!["p/1".into(), "p2".into()],
        action: ProposalBulkAction::Approve,
        revised_at: Some(BTreeMap::from([("p2".to_owned(), 1794700100)])),
    };
    let decided = now(backend.decide_proposals(bulk)).unwrap();
    assert_eq!((decided.applied, decided.pending), (1, 1));
    assert_eq!(decided.skipped[0].reason, ProposalSkipReason::Stale);
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/proposals/page?budget=b%201&state=pending&size=2 [tok] -",
            "GET /api/v1/proposals/page?budget=b%201&size=2&after=9~p1 [tok] -",
            "GET /api/v1/proposals/counts?budget=b%201 [tok] -",
            "GET /api/v1/proposals/p%2F1?budget=b%201 [tok] -",
            r#"POST /api/v1/proposals?budget=b%201 [tok] {"data":{"action":{"type":"rename_category","category_id":"cat-pets","name":"Pets and vet"},"note":"Shorter"}}"#,
            "POST /api/v1/proposals/p%2F1/approve?budget=b%201&revised_at=1794700100 [tok] -",
            "POST /api/v1/proposals/p%2F1/reject?budget=b%201 [tok] -",
            r#"POST /api/v1/proposals/bulk?budget=b%201 [tok] {"data":{"ids":["p/1","p2"],"action":{"type":"approve"},"revised_at":{"p2":1794700100}}}"#,
        ]
    );
}

#[test]
fn proposals_refusals_become_the_errors_the_inbox_acts_on() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    let stale = "The budget changed since this was proposed";
    wire.refusal(409, "conflict", stale)
        .refusal(409, "feature-disabled", "Proposals are off on this server")
        .refusal(404, "not-found", "Proposal not found");
    assert_eq!(
        now(backend.approve_proposal("p1", None)).unwrap_err(),
        BackendError::Conflict(stale.into())
    );
    assert_eq!(
        now(backend.reject_proposal("p1")).unwrap_err(),
        BackendError::FeatureDisabled
    );
    assert_eq!(
        now(backend.proposal("p1")).unwrap_err(),
        BackendError::NotFound
    );
}
