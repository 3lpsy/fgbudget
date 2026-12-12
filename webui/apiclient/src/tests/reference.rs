//! The reference data routes: what goes out, and what the server's answers become.
use fgbudget_webui_model::{
    Date, PageRequest, ReferenceApi, ReferenceContextInput, ReferenceJobInput, ReferenceLifespan,
    ReferencePatch, ReferenceQuery, ReferenceRule, ReferenceSource, ReferenceState,
    ReferenceStoreInput,
};

use super::{Canned, now};
use crate::HttpBackend;

const DOCUMENT: &str = r#"{ "id": "ref/1", "title": "Orders", "source": "upload",
  "file_name": "orders.csv", "chars": 120, "lines": 4, "lifespan": "until",
  "until": "2026-12-01", "state": "active", "context_terms": ["parcelbay"],
  "created_at": "2026-11-15T18:20:00Z", "updated_at": "2026-11-15T18:20:00Z", "done_at": null }"#;

const JOB: &str = r#"{ "id": "job-1", "document_id": "ref/1", "state": "running",
  "failure": null, "scope": { "from": "2026-11-01", "to": "2026-11-15", "account_id": null,
  "include_categorized": false, "use_model": true }, "rules": [], "counts": { "in_scope": 0,
  "entries": 0, "tied": 0, "unclear": 0, "by_rule": 0, "by_model": 0, "unchanged": 0,
  "proposed": 0, "not_proposed": 0, "model_failed": 0 }, "proposal_ids": [], "results": [],
  "started_at": "2026-11-15T18:21:00Z", "finished_at": null }"#;

fn detail() -> String {
    format!(
        r#"{{ "document": {DOCUMENT}, "text": "2026-11-14 Garden hose 7.25", "entries": 1,
  "passages": 1, "jobs": [{JOB}] }}"#
    )
}

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

#[test]
fn reference_reads_go_out_as_the_server_reads_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    wire.data(
        r#"{ "enabled": true, "is_model_on": true, "is_proposals_on": true, "active": 2,
  "expiring": 1, "stale": 0, "done": 3, "max_documents": 50, "max_document_chars": 100000,
  "context_chars": 1500 }"#,
    )
    .data(&format!(r#"{{ "items": [{DOCUMENT}], "next": "c1" }}"#))
    .data(&detail())
    .data(JOB)
    .data(r#"{ "passages": [{ "document_id": "ref/1", "title": "Orders", "text": "Hose" }] }"#);

    let summary = now(backend.reference_summary()).unwrap();
    assert_eq!(
        (summary.count(ReferenceState::Done), summary.total()),
        (3, 6)
    );
    let query = ReferenceQuery {
        state: Some(ReferenceState::Active),
        search: " orders ".into(),
    };
    let page = now(backend.reference_page(query, PageRequest::first(50))).unwrap();
    assert_eq!(page.items[0].source, ReferenceSource::Upload);
    assert_eq!(page.items[0].lifespan_words(), "Until 2026-12-01");
    let found = now(backend.reference_document("ref/1")).unwrap();
    assert_eq!((found.entries, found.jobs.len()), (1, 1));
    assert!(
        now(backend.reference_job("job-1"))
            .unwrap()
            .finished_at
            .is_none()
    );
    let input = ReferenceContextInput {
        payee: "Parcelbay".into(),
        amount: -725,
        date: day("2026-11-14"),
    };
    let context = now(backend.reference_context(input)).unwrap();
    assert_eq!(context.passages[0].title, "Orders");
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/reference/summary?budget=b%201 [tok] -",
            "GET /api/v1/reference/page?budget=b%201&state=active&search=orders&size=50 [tok] -",
            "GET /api/v1/reference/documents/ref%2F1?budget=b%201 [tok] -",
            "GET /api/v1/reference/jobs/job-1?budget=b%201 [tok] -",
            r#"POST /api/v1/reference/context?budget=b%201 [tok] {"data":{"payee":"Parcelbay","amount":-725,"date":"2026-11-14"}}"#,
        ]
    );
}

#[test]
fn reference_writes_send_only_the_fields_given() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    let detail = detail();
    wire.data(&detail).data(&detail).data("null").data(JOB);

    let input = ReferenceStoreInput {
        title: "Orders".into(),
        text: "2026-11-14 Garden hose 7.25".into(),
        ..ReferenceStoreInput::default()
    };
    now(backend.add_reference(input)).unwrap();
    let patch = ReferencePatch {
        lifespan: Some(ReferenceLifespan::Forever),
        ..ReferencePatch::default()
    };
    now(backend.update_reference("ref/1", patch)).unwrap();
    now(backend.delete_reference("ref/1")).unwrap();
    let job = ReferenceJobInput {
        from: day("2026-11-01"),
        to: day("2026-11-15"),
        account_id: None,
        include_categorized: false,
        use_model: true,
        rules: vec![ReferenceRule {
            contains: "hose".into(),
            category_id: "garden".into(),
        }],
    };
    now(backend.start_reference_job("ref/1", job)).unwrap();
    assert_eq!(
        wire.sent(),
        [
            r#"POST /api/v1/reference?budget=b%201 [tok] {"data":{"title":"Orders","source":"paste","text":"2026-11-14 Garden hose 7.25","lifespan":"job","context_terms":[]}}"#,
            r#"PATCH /api/v1/reference/documents/ref%2F1?budget=b%201 [tok] {"data":{"lifespan":"forever"}}"#,
            "DELETE /api/v1/reference/documents/ref%2F1?budget=b%201 [tok] -",
            r#"POST /api/v1/reference/documents/ref%2F1/jobs?budget=b%201 [tok] {"data":{"from":"2026-11-01","to":"2026-11-15","include_categorized":false,"use_model":true,"rules":[{"contains":"hose","category_id":"garden"}]}}"#,
        ]
    );
}
