//! Proposals on the pretend server: what waits, what approving changes and takes back, a
//! preview that fell behind, a failure, a rejection and many decided at once.
use super::{everything, november, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, MonthApi, PageApi, PageRequest, ProposalAction, ProposalApi, ProposalBulkAction,
    ProposalBulkInput, ProposalInput, ProposalOrigin, ProposalSkipReason, ProposalState,
    ProposalUndo, RuleApi, SettingsApi, TransactionApi, TransactionQuery, take_back,
};

fn pending(backend: &FixtureBackend) -> u32 {
    now(backend.proposal_counts()).unwrap().pending
}

fn dining(backend: &FixtureBackend) -> i64 {
    let month = now(backend.budget_month(november())).unwrap();
    let mut categories = month.groups.iter().flat_map(|group| &group.categories);
    let found = categories.find(|category| category.id == "cat-dining");
    found.unwrap().budgeted
}

fn category_of(backend: &FixtureBackend, id: &str) -> Option<String> {
    let rows = now(backend.transactions(TransactionQuery::default(), everything())).unwrap();
    let row = rows.items.into_iter().find(|row| row.id == id).unwrap();
    row.category_name
}

#[test]
fn proposals_fixture_lists_every_origin_newest_first_with_skips_and_more() {
    let backend = FixtureBackend::default();
    assert!(now(backend.about()).unwrap().features.proposals);
    let waiting = Some(ProposalState::Pending);
    let first = now(backend.proposal_page(waiting, PageRequest::first(3))).unwrap();
    assert_eq!(first.items.len(), 3);
    let after = PageRequest::first(3).following(&first).unwrap();
    let rest = now(backend.proposal_page(waiting, after)).unwrap();
    let all: Vec<_> = first.items.into_iter().chain(rest.items).collect();
    assert_eq!(all.len(), 6);
    assert_eq!(pending(&backend), 7);
    assert!(
        all.windows(2)
            .all(|pair| pair[0].created_at > pair[1].created_at)
    );
    let whole = now(backend.proposal_page(None, PageRequest::default())).unwrap();
    for origin in [
        ProposalOrigin::Person,
        ProposalOrigin::ApiKey,
        ProposalOrigin::Assistant,
        ProposalOrigin::Mcp,
        ProposalOrigin::Mail,
        ProposalOrigin::Reference,
    ] {
        assert!(
            whole.items.iter().any(|row| row.origin == origin),
            "{origin:?}"
        );
    }
    let groceries = now(backend.proposal("prop-1")).unwrap();
    assert_eq!(groceries.proposer(), "Assistant, for Sam");
    assert_eq!(
        (groceries.preview.affected, groceries.preview.skipped),
        (2, 2)
    );
    let reasons: Vec<_> = groceries
        .preview
        .rows
        .iter()
        .map(|row| row.skipped.as_deref())
        .collect();
    assert_eq!(reasons, [None, None, Some("transfer"), Some("not_found")]);
    let trip = now(backend.proposal("prop-6")).unwrap();
    assert_eq!(
        (
            trip.proposer().as_str(),
            trip.preview.rows.len(),
            trip.preview.more
        ),
        ("Alex", 3, 2)
    );
    assert_eq!(now(backend.proposal("prop-0")), Err(BackendError::NotFound));
}

#[test]
fn proposals_fixture_approve_applies_and_its_undo_takes_it_back() {
    let backend = FixtureBackend::default();
    assert_eq!(category_of(&backend, "tx-greenway"), None);
    let done = now(backend.approve_proposal("prop-1", None)).unwrap();
    assert_eq!(
        (done.proposal.state, done.pending),
        (ProposalState::Applied, 6)
    );
    assert_eq!(done.proposal.decided_by.as_deref(), Some("Sam"));
    assert_eq!(
        category_of(&backend, "tx-greenway").as_deref(),
        Some("Groceries")
    );
    let undo = done.proposal.undo.unwrap();
    assert!(matches!(&undo, ProposalUndo::RestoreTransactions { rows } if rows.len() == 2));
    now(take_back(&backend, undo)).unwrap();
    assert_eq!(category_of(&backend, "tx-greenway"), None);
    // Decided once: a second approval or a rejection loses.
    assert!(matches!(
        now(backend.approve_proposal("prop-1", None)),
        Err(BackendError::Conflict(_))
    ));
    assert!(matches!(
        now(backend.reject_proposal("prop-1")),
        Err(BackendError::Conflict(_))
    ));

    let rules = now(backend.rules()).unwrap().len();
    let made = now(backend.approve_proposal("prop-3", None)).unwrap();
    assert_eq!(now(backend.rules()).unwrap().len(), rules + 1);
    now(take_back(&backend, made.proposal.undo.unwrap())).unwrap();
    assert_eq!(now(backend.rules()).unwrap().len(), rules);
}

#[test]
fn proposals_fixture_a_stale_approval_replaces_the_preview_then_applies() {
    let backend = FixtureBackend::default();
    let before = now(backend.proposal("prop-2")).unwrap();
    assert_eq!(before.preview.rows[0].before_amount, Some(24_000));
    let refused = now(backend.approve_proposal("prop-2", None));
    assert!(
        matches!(refused, Err(BackendError::Conflict(_))),
        "{refused:?}"
    );
    let moved = now(backend.proposal("prop-2")).unwrap();
    assert!(moved.is_pending() && moved.revised_at.is_some());
    assert_eq!(moved.preview.rows[0].before_amount, Some(25_000));
    assert_eq!((dining(&backend), pending(&backend)), (25_000, 7));
    let done = now(backend.approve_proposal("prop-2", moved.revised_at)).unwrap();
    assert_eq!(dining(&backend), 30_000);
    now(take_back(&backend, done.proposal.undo.unwrap())).unwrap();
    assert_eq!(dining(&backend), 25_000);
}

#[test]
fn proposals_fixture_a_failure_keeps_its_reason_and_a_rejection_changes_nothing() {
    let backend = FixtureBackend::default();
    let refused = now(backend.approve_proposal("prop-7", None));
    assert!(
        matches!(refused, Err(BackendError::Conflict(_))),
        "{refused:?}"
    );
    let failed = now(backend.proposal("prop-7")).unwrap();
    assert_eq!(failed.state, ProposalState::Failed);
    assert!(failed.reason.is_some_and(|reason| !reason.is_empty()));
    let rejected = now(backend.reject_proposal("prop-5")).unwrap();
    assert_eq!(
        (rejected.proposal.state, rejected.pending),
        (ProposalState::Rejected, 5)
    );
    assert_eq!(rejected.proposal.undo, None);
    let gone = now(backend.reject_proposal("prop-0"));
    assert_eq!(gone.unwrap_err(), BackendError::NotFound);
}

#[test]
fn proposals_fixture_bulk_decides_each_on_its_own_and_says_why_it_skipped() {
    let backend = FixtureBackend::default();
    let ids = ["prop-2", "prop-3", "prop-7", "prop-0", "prop-3"];
    let input = |action| ProposalBulkInput {
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        action,
        revised_at: None,
    };
    let done = now(backend.decide_proposals(input(ProposalBulkAction::Approve))).unwrap();
    assert_eq!((done.applied, done.pending), (1, 5));
    let skipped: Vec<_> = done
        .skipped
        .iter()
        .map(|row| (row.id.as_str(), row.reason))
        .collect();
    assert_eq!(
        skipped,
        [
            ("prop-2", ProposalSkipReason::Stale),
            ("prop-7", ProposalSkipReason::Failed),
            ("prop-0", ProposalSkipReason::NotFound),
        ]
    );
    assert!(matches!(
        done.undo.as_slice(),
        [ProposalUndo::DeleteRule { .. }]
    ));
    let rejected = now(backend.decide_proposals(input(ProposalBulkAction::Reject))).unwrap();
    assert_eq!((rejected.applied, rejected.pending), (1, 4));
    let not_pending = rejected
        .skipped
        .iter()
        .filter(|row| row.reason == ProposalSkipReason::NotPending);
    assert_eq!(not_pending.count(), 2);
}

#[test]
fn proposals_fixture_propose_previews_and_off_or_read_only_refuses() {
    let backend = FixtureBackend::default();
    let rename = ProposalInput {
        action: ProposalAction::RenameCategory {
            category_id: "cat-fuel".into(),
            name: "Fuel and tolls".into(),
        },
        note: "Tolls land here too.".into(),
    };
    let made = now(backend.propose(rename.clone())).unwrap();
    assert_eq!(
        (made.kind.as_str(), made.origin),
        ("rename_category", ProposalOrigin::Person)
    );
    assert_eq!(
        made.preview.rows[0].after.as_deref(),
        Some("Fuel and tolls")
    );
    assert_eq!(pending(&backend), 8);
    let newest = now(backend.proposal_page(None, PageRequest::first(1))).unwrap();
    assert_eq!(newest.items[0].id, made.id);
    let nothing = ProposalInput {
        action: ProposalAction::SetCategory {
            transaction_ids: vec!["tx-long-gone".into()],
            category_id: None,
        },
        note: String::new(),
    };
    assert!(matches!(
        now(backend.propose(nothing)),
        Err(BackendError::Conflict(_))
    ));

    let off = FixtureBackend::without_features();
    assert!(!now(off.about()).unwrap().features.proposals);
    let counts = now(off.proposal_counts()).unwrap();
    assert_eq!((counts.enabled, counts.pending), (false, 0));
    assert!(
        now(off.proposal_page(None, PageRequest::default()))
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(
        now(off.propose(rename.clone())),
        Err(BackendError::FeatureDisabled)
    );
    assert_eq!(
        now(off.approve_proposal("prop-1", None)).unwrap_err(),
        BackendError::FeatureDisabled
    );
    let reader = FixtureBackend::read_only();
    assert_eq!(
        now(reader.reject_proposal("prop-1")).unwrap_err(),
        BackendError::Forbidden
    );
    assert_eq!(
        now(reader.propose(rename)).unwrap_err(),
        BackendError::Forbidden
    );
    // The inbox's own lists are untouched by any of it.
    assert!(now(reader.inbox_page(None, PageRequest::default())).is_ok());
}
