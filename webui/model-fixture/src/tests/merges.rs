//! Merging and splitting apart on the pretend server, on the Saffron Table pair it seeds.
use super::{everything, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, Date, InboxApi, MergeKind, MergeSource, Merged, Resolution, Transaction,
    TransactionApi, TransactionQuery,
};

const ENTERED: &str = "tx-saffron-entered";
const BANK: &str = "tx-saffron-bank";

fn saffron(backend: &FixtureBackend) -> Vec<Transaction> {
    let query = TransactionQuery {
        search: "Saffron".into(),
        from: Some(Date::clamped(2026, 11, 1)),
        ..Default::default()
    };
    now(backend.transactions(query, everything()))
        .unwrap()
        .items
}

fn offered(backend: &FixtureBackend, id: &str) -> Vec<String> {
    let found = now(backend.merge_candidates(id)).unwrap();
    found.items.into_iter().map(|c| c.transaction.id).collect()
}

#[test]
fn fixture_merge_offers_the_bank_twin_first_keeps_one_row_and_splits_it_apart() {
    let backend = FixtureBackend::default();
    let found = now(backend.merge_candidates(ENTERED)).unwrap().items;
    let first = &found[0];
    assert_eq!(first.transaction.id, BANK);
    assert_eq!(
        (
            first.source,
            first.score,
            first.amount_off,
            first.days_apart
        ),
        (MergeSource::Bank, 100, 0, 0)
    );
    assert!(found.windows(2).all(|pair| pair[0].score >= pair[1].score));
    // Asked the other way round, the entered twin says an Actual client made it.
    let entered = now(backend.merge_candidates(BANK)).unwrap().items;
    assert_eq!(entered[0].transaction.id, ENTERED);
    assert_eq!(entered[0].source, MergeSource::Phone);
    for candidate in &found {
        let other = &candidate.transaction;
        assert_eq!(other.account_id, "acct-credit");
        assert!(other.id != ENTERED && other.amount < 0 && !candidate.counterpart);
        let larger = other.amount.abs().max(6_400);
        assert!(candidate.amount_off * 100 <= larger * 20 && candidate.days_apart <= 5);
    }
    let duplicates = || now(backend.inbox_counts()).unwrap().duplicates;
    assert_eq!(duplicates(), 1);

    let merged = now(backend.merge_transactions(ENTERED, BANK)).unwrap();
    let standing = Merged {
        count: 1,
        can_split: true,
        kind: MergeKind::Merge,
    };
    assert_eq!(
        (merged.id.as_str(), merged.merged),
        (ENTERED, Some(standing))
    );
    assert_eq!(
        (
            merged.category_name.as_deref(),
            merged.cleared,
            merged.imported
        ),
        (Some("Dining out"), true, true)
    );
    assert_eq!(saffron(&backend), vec![merged]);
    assert_eq!(duplicates(), 0);

    let apart = now(backend.split_apart(ENTERED)).unwrap();
    assert_eq!(apart.restored.id, BANK);
    assert!(apart.restored.imported && apart.restored.needs_category);
    let kept = apart.kept.unwrap();
    assert_eq!(
        (kept.merged, kept.cleared, kept.imported),
        (None, false, false)
    );
    assert_eq!(saffron(&backend).len(), 2);
    // Said to be two purchases: not offered again, not asked about, nothing left to split.
    assert!(!offered(&backend, ENTERED).contains(&BANK.to_owned()));
    assert!(!offered(&backend, BANK).contains(&ENTERED.to_owned()));
    assert_eq!(duplicates(), 0);
    assert_eq!(
        now(backend.split_apart(ENTERED)),
        Err(BackendError::NotFound)
    );
}

#[test]
fn fixture_merge_refuses_itself_another_account_a_reconciled_row_and_a_reader() {
    let backend = FixtureBackend::default();
    let refused = |id: &str, other: &str| now(backend.merge_transactions(id, other)).unwrap_err();
    assert!(matches!(
        refused(ENTERED, ENTERED),
        BackendError::Invalid(_)
    ));
    assert!(matches!(
        refused(ENTERED, "tx-tidewater"),
        BackendError::Invalid(_)
    ));
    assert_eq!(refused(ENTERED, "tx-nowhere"), BackendError::NotFound);
    assert_eq!(
        now(backend.merge_candidates("tx-nowhere")).unwrap_err(),
        BackendError::NotFound
    );
    let all = now(backend.transactions(TransactionQuery::default(), everything())).unwrap();
    let locked: Vec<&Transaction> = all
        .items
        .iter()
        .filter(|row| row.reconciled && row.payee_name == "Paycheck")
        .collect();
    assert!(matches!(
        refused(&locked[0].id, &locked[1].id),
        BackendError::Conflict(_)
    ));
    assert_eq!(saffron(&backend).len(), 2);

    let reader = FixtureBackend::read_only();
    assert!(offered(&reader, ENTERED).contains(&BANK.to_owned()));
    assert_eq!(
        now(reader.merge_transactions(ENTERED, BANK)),
        Err(BackendError::Forbidden)
    );
    assert_eq!(
        now(reader.split_apart(ENTERED)),
        Err(BackendError::Forbidden)
    );
}

#[test]
fn fixture_merge_from_the_inbox_is_recorded_and_keep_both_is_remembered() {
    let backend = FixtureBackend::default();
    now(backend.resolve_inbox("inbox-3", Resolution::Merge)).unwrap();
    let left = saffron(&backend);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, BANK);
    assert_eq!(left[0].merged.map(|merged| merged.count), Some(1));
    assert_eq!(now(backend.split_apart(BANK)).unwrap().restored.id, ENTERED);

    let backend = FixtureBackend::default();
    now(backend.resolve_inbox("inbox-3", Resolution::KeepBoth)).unwrap();
    assert_eq!(saffron(&backend).len(), 2);
    assert!(!offered(&backend, ENTERED).contains(&BANK.to_owned()));
    // Merging the pair all the same is allowed and forgets that.
    now(backend.merge_transactions(BANK, ENTERED)).unwrap();
    assert_eq!(saffron(&backend).len(), 1);
}

#[test]
fn fixture_merge_gives_back_only_what_was_not_edited_since() {
    let backend = FixtureBackend::default();
    let merged = now(backend.merge_transactions(BANK, ENTERED)).unwrap();
    assert_eq!(merged.category_name.as_deref(), Some("Dining out"));
    let edit = fgbudget_webui_model::TransactionInput {
        date: merged.date,
        account_id: merged.account_id.clone(),
        payee_name: merged.payee_name.clone(),
        category_id: Some("cat-groceries".into()),
        amount: merged.amount,
        notes: "shared".into(),
        cleared: merged.cleared,
        transfer_account_id: None,
        splits: Vec::new(),
    };
    now(backend.update_transaction(BANK, edit)).unwrap();
    let apart = now(backend.split_apart(BANK)).unwrap();
    let kept = apart.kept.unwrap();
    assert_eq!(kept.category_id.as_deref(), Some("cat-groceries"));
    assert_eq!((kept.notes.as_str(), kept.merged), ("shared", None));
    assert_eq!(apart.restored.category_name.as_deref(), Some("Dining out"));
}

#[test]
fn fixture_merge_offers_a_transfers_other_side_as_counterpart_and_merges_there() {
    const TRANSFER: &str = "tx-to-savings";
    const ARRIVAL: &str = "tx-savings-arrival";
    let backend = FixtureBackend::default();
    let found = now(backend.merge_candidates(TRANSFER)).unwrap().items;
    assert_eq!(found.len(), 1, "{found:?}");
    let arrival = &found[0];
    assert_eq!(arrival.transaction.id, ARRIVAL);
    assert_eq!(arrival.transaction.account_id, "acct-savings");
    assert!(arrival.counterpart);
    assert_eq!(
        (arrival.link, arrival.amount_off, arrival.days_apart),
        (MergeKind::Merge, 0, 0)
    );
    // The arrival alone is a plain row: nothing marks its own candidates as a counterpart.
    let own = now(backend.merge_candidates(ARRIVAL)).unwrap().items;
    assert!(own.iter().all(|candidate| !candidate.counterpart));

    let merged = now(backend.merge_transactions(TRANSFER, ARRIVAL)).unwrap();
    let standing = Merged {
        count: 1,
        can_split: true,
        kind: MergeKind::Merge,
    };
    assert_eq!(
        (merged.id.as_str(), merged.merged, merged.amount),
        (TRANSFER, Some(standing), -50_000)
    );
    assert!(offered(&backend, TRANSFER).is_empty());

    let apart = now(backend.split_apart(TRANSFER)).unwrap();
    assert_eq!(apart.restored.id, ARRIVAL);
    assert_eq!(apart.restored.transfer_account_id, None);
    // A pair a person split apart is not offered again.
    assert!(offered(&backend, TRANSFER).is_empty());
}
