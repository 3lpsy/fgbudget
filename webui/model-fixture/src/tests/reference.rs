//! Reference data on the pretend server: the household's seed, a job that ties lines to
//! transactions and files proposals, the bounds on what is kept, and a server with it off.
use super::now;
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, Date, PageRequest, ProposalApi, ProposalOrigin, ReferenceApi,
    ReferenceContextInput, ReferenceJobInput, ReferenceLifespan, ReferencePatch, ReferenceQuery,
    ReferenceRule, ReferenceSource, ReferenceState, ReferenceStoreInput,
};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn november(rules: Vec<ReferenceRule>) -> ReferenceJobInput {
    ReferenceJobInput {
        from: day("2026-11-01"),
        to: day("2026-11-16"),
        account_id: None,
        include_categorized: false,
        use_model: true,
        rules,
    }
}

#[test]
fn the_seed_has_a_document_in_every_state() {
    let backend = FixtureBackend::default();
    let summary = now(backend.reference_summary()).unwrap();
    assert!(summary.enabled && summary.is_model_on);
    for state in ReferenceState::ALL {
        assert!(summary.count(state) > 0, "{state:?}");
    }
    let query = ReferenceQuery {
        state: Some(ReferenceState::Expiring),
        search: String::new(),
    };
    let page = now(backend.reference_page(query, PageRequest::first(10))).unwrap();
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.items[0].title, "Holiday gift list");
    let found = now(backend.reference_document("ref-orders")).unwrap();
    assert_eq!((found.entries, found.passages), (3, 2));
    assert_eq!(found.document.source, ReferenceSource::Upload);
}

#[test]
fn a_job_ties_lines_and_files_one_proposal_per_category() {
    let backend = FixtureBackend::default();
    let rule = ReferenceRule {
        contains: "board game".into(),
        category_id: "cat-hobbies".into(),
    };
    let job = now(backend.start_reference_job("ref-orders", november(vec![rule]))).unwrap();
    let counts = &job.counts;
    assert_eq!((counts.entries, counts.tied), (3, 2));
    assert_eq!(
        (counts.by_rule, counts.by_model, counts.proposed),
        (1, 1, 2)
    );
    assert_eq!(job.proposal_ids.len(), 2);
    let proposal = now(backend.proposal(&job.proposal_ids[0])).unwrap();
    assert_eq!(proposal.origin, ProposalOrigin::Reference);
    assert_eq!(proposal.origin_ref.as_deref(), Some(job.id.as_str()));
    let document = now(backend.reference_document("ref-orders")).unwrap();
    assert_eq!(document.document.state, ReferenceState::Done);
    assert_eq!(document.jobs[0].id, job.id);
    let again = now(backend.start_reference_job("ref-orders", november(Vec::new())));
    assert!(matches!(again, Err(BackendError::Conflict(_))));
    let wide = ReferenceJobInput {
        from: day("2025-01-01"),
        ..november(Vec::new())
    };
    let refused = now(backend.start_reference_job("ref-pharmacy", wide));
    assert!(matches!(refused, Err(BackendError::Invalid(_))));
}

#[test]
fn documents_are_cleaned_bounded_and_given_new_lifespans() {
    let backend = FixtureBackend::default();
    let input = ReferenceStoreInput {
        title: "  Garden   notes ".into(),
        text: "Garden hose\r\nSeeds\u{7}\n".into(),
        context_terms: vec!["Corner Garden".into(), "corner  garden".into()],
        ..ReferenceStoreInput::default()
    };
    let added = now(backend.add_reference(input.clone())).unwrap();
    assert_eq!(added.document.title, "Garden notes");
    assert_eq!(added.text, "Garden hose\nSeeds");
    assert_eq!(added.document.context_terms, ["corner garden"]);
    let file = ReferenceStoreInput {
        source: ReferenceSource::Upload,
        file_name: Some("orders.pdf".into()),
        ..input.clone()
    };
    assert!(matches!(
        now(backend.add_reference(file)),
        Err(BackendError::Invalid(_))
    ));
    let past = ReferenceStoreInput {
        lifespan: ReferenceLifespan::Until,
        until: Some(day("2026-01-01")),
        ..input
    };
    assert!(matches!(
        now(backend.add_reference(past)),
        Err(BackendError::Invalid(_))
    ));
    let patch = ReferencePatch {
        lifespan: Some(ReferenceLifespan::Forever),
        ..ReferencePatch::default()
    };
    let used = now(backend.update_reference("ref-october", patch)).unwrap();
    assert_eq!(used.document.state, ReferenceState::Active);
    let asked = ReferenceContextInput {
        payee: "Corner Garden Center".into(),
        amount: -725,
        date: day("2026-11-14"),
    };
    let context = now(backend.reference_context(asked)).unwrap();
    assert_eq!(context.passages[0].title, "Garden notes");
    now(backend.delete_reference(&added.document.id)).unwrap();
    let gone = now(backend.reference_document(&added.document.id));
    assert!(matches!(gone, Err(BackendError::NotFound)));
}

#[test]
fn a_server_without_it_lists_nothing_and_refuses_the_rest() {
    let backend = FixtureBackend::without_features();
    assert!(!now(backend.reference_summary()).unwrap().enabled);
    let page = now(backend.reference_page(ReferenceQuery::default(), PageRequest::first(10)));
    assert!(page.unwrap().items.is_empty());
    let added = now(backend.add_reference(ReferenceStoreInput::default()));
    assert!(matches!(added, Err(BackendError::FeatureDisabled)));
    let read = now(backend.reference_document("ref-orders"));
    assert!(matches!(read, Err(BackendError::FeatureDisabled)));
}

#[test]
fn reference_entries_and_context_follow_the_open_budgets_date_format() {
    let backend = FixtureBackend::abroad();
    let input = ReferenceStoreInput {
        title: "Spring orders".into(),
        text: "03.09.2026 Desk 12.50\n\n09.03.2026 Pen 6.25".into(),
        lifespan: ReferenceLifespan::Forever,
        context_terms: vec!["Stationer".into()],
        ..ReferenceStoreInput::default()
    };
    let made = now(backend.add_reference(input)).unwrap();
    assert_eq!(made.entries, 2);
    let query = ReferenceContextInput {
        payee: "Stationer".into(),
        amount: -999,
        date: day("2026-03-09"),
    };
    let context = now(backend.reference_context(query)).unwrap();
    assert_eq!(context.passages.len(), 1);
    assert_eq!(context.passages[0].text, "09.03.2026 Pen 6.25");
}
