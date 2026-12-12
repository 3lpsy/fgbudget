//! Linking two rows as one transfer on the pretend server, on the card payment it seeds.
use super::{everything, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, MergeCandidate, MergeKind, Merged, Transaction, TransactionApi, TransactionQuery,
};

const OUT: &str = "tx-card-payment-out";
const IN: &str = "tx-card-payment-in";

fn halves(backend: &FixtureBackend) -> (Transaction, Transaction) {
    let rows = now(backend.transactions(TransactionQuery::default(), everything()))
        .unwrap()
        .items;
    let find = |id: &str| rows.iter().find(|row| row.id == id).unwrap().clone();
    (find(OUT), find(IN))
}

fn twins(backend: &FixtureBackend, id: &str) -> Vec<MergeCandidate> {
    let found = now(backend.merge_candidates(id)).unwrap().items;
    found
        .into_iter()
        .filter(|candidate| candidate.link == MergeKind::Transfer)
        .collect()
}

#[test]
fn fixture_link_offers_the_other_half_links_both_and_splits_them_apart() {
    let backend = FixtureBackend::default();
    let (out, back) = halves(&backend);
    assert!(!out.is_transfer() && !back.is_transfer());
    assert_eq!((out.amount, back.amount), (-25_000, 25_000));
    let offered = twins(&backend, OUT);
    assert_eq!(offered.len(), 1);
    assert_eq!(
        (
            offered[0].transaction.id.as_str(),
            offered[0].score,
            offered[0].amount_off,
            offered[0].days_apart
        ),
        (IN, 100, 0, 0)
    );
    assert_eq!(twins(&backend, IN)[0].transaction.id, OUT);

    let linked = now(backend.link_transfer(OUT, IN)).unwrap();
    let standing = Some(Merged {
        count: 1,
        can_split: true,
        kind: MergeKind::Transfer,
    });
    assert_eq!(
        (
            linked.id.as_str(),
            linked.transfer_account_id.as_deref(),
            linked.merged
        ),
        (OUT, Some("acct-credit"), standing)
    );
    assert_eq!(linked.payee_name, "Transfer to Credit card");
    let (out, back) = halves(&backend);
    assert_eq!(
        (back.transfer_account_id.as_deref(), back.merged),
        (Some("acct-checking"), standing)
    );
    assert!(!out.needs_category && !back.needs_category);
    assert_eq!((out.amount, back.amount), (-25_000, 25_000));
    assert!(twins(&backend, OUT).is_empty());

    // Asked on the other half, the half the link was asked on is the one kept.
    let apart = now(backend.split_apart(IN)).unwrap();
    assert_eq!(
        (apart.kept.unwrap().id.as_str(), apart.restored.id.as_str()),
        (OUT, IN)
    );
    let (out, back) = halves(&backend);
    for row in [&out, &back] {
        assert!(!row.is_transfer() && row.merged.is_none());
        assert_eq!(row.payee_name, "Card payment");
    }
    // Said to be two: not offered again, and nothing is left to split.
    assert!(twins(&backend, OUT).is_empty() && twins(&backend, IN).is_empty());
    assert_eq!(now(backend.split_apart(OUT)), Err(BackendError::NotFound));
    // Linking the pair all the same is allowed and forgets that.
    now(backend.link_transfer(IN, OUT)).unwrap();
    assert!(halves(&backend).0.is_transfer());
}

#[test]
fn fixture_link_refuses_one_account_one_direction_a_transfer_and_a_reader() {
    let backend = FixtureBackend::default();
    let refused = |id: &str, other: &str| now(backend.link_transfer(id, other)).unwrap_err();
    assert!(matches!(refused(OUT, OUT), BackendError::Invalid(_)));
    // The same account, and money out twice.
    assert!(matches!(
        refused(OUT, "tx-tidewater"),
        BackendError::Invalid(_)
    ));
    assert!(matches!(
        refused(OUT, "tx-greenway-2"),
        BackendError::Invalid(_)
    ));
    assert!(matches!(
        refused(IN, "tx-to-savings"),
        BackendError::Invalid(_)
    ));
    assert_eq!(refused(OUT, "tx-nowhere"), BackendError::NotFound);
    assert!(!halves(&backend).0.is_transfer());

    let reader = FixtureBackend::read_only();
    assert_eq!(twins(&reader, OUT).len(), 1);
    assert_eq!(
        now(reader.link_transfer(OUT, IN)),
        Err(BackendError::Forbidden)
    );
}

#[test]
fn fixture_confirmation_uses_each_import_once_and_removes_an_unimported_peer_on_undo() {
    use fgbudget_webui_model::ConfirmTransfer;
    let backend = FixtureBackend::default();
    let mut input = ConfirmTransfer {
        account_id: "acct-checking".into(),
        other_id: None,
        category_id: None,
    };
    assert!(matches!(
        now(backend.confirm_transfer(IN, input.clone())),
        Err(BackendError::Conflict(_))
    ));
    input.other_id = Some(OUT.into());
    let linked = now(backend.confirm_transfer(IN, input.clone())).unwrap();
    assert_eq!(linked.transfer_transaction_id.as_deref(), Some(OUT));
    assert_eq!(
        now(backend.confirm_transfer(IN, input.clone())).unwrap(),
        linked
    );
    assert_eq!(
        now(backend.transaction(OUT))
            .unwrap()
            .transfer_transaction_id
            .as_deref(),
        Some(IN)
    );
    now(backend.split_apart(OUT)).unwrap();

    input.account_id = "acct-savings".into();
    input.other_id = None;
    let linked = now(backend.confirm_transfer(IN, input)).unwrap();
    let peer_id = linked.transfer_transaction_id.unwrap();
    assert_eq!(
        now(backend.transaction(&peer_id)).unwrap().amount,
        -linked.amount
    );
    let undo = now(backend.split_apart(&peer_id)).unwrap();
    assert!(undo.kept.is_none());
    assert_eq!(undo.restored.id, IN);
    assert_eq!(
        now(backend.transaction(&peer_id)),
        Err(BackendError::NotFound)
    );
}

#[test]
fn credit_payment_follows_the_receiving_account_from_either_register() {
    use fgbudget_webui_model::AccountApi;
    let backend = FixtureBackend::default();
    let accounts = now(backend.accounts()).unwrap();
    let (out, receipt) = halves(&backend);
    assert!(out.is_credit_payment_suggestion(&accounts));
    assert!(receipt.is_credit_payment_suggestion(&accounts));
    assert!(!out.is_credit_payment(&accounts));
    let mut ordinary = out.clone();
    ordinary.has_transfer_text = false;
    assert!(!ordinary.is_credit_payment_suggestion(&accounts));
    let linked = now(backend.link_transfer(OUT, IN)).unwrap();
    assert!(linked.is_credit_payment(&accounts));
    assert!(
        now(backend.transaction(IN))
            .unwrap()
            .is_credit_payment(&accounts)
    );
    assert!(!linked.is_credit_payment_suggestion(&accounts));
    assert!(
        !now(backend.transaction("tx-to-savings"))
            .unwrap()
            .is_credit_payment(&accounts)
    );
}
