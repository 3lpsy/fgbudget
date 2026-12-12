//! What the pretend model proposes, and that asking writes nothing.
use super::{everything, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, Confidence, Date, PayeeApi, SuggestionDraft, TransactionApi, TransactionQuery,
};

fn draft(payee: &str) -> SuggestionDraft {
    SuggestionDraft {
        payee_name: payee.into(),
        amount: -1_250,
        date: Date::clamped(2026, 11, 16),
        account_id: "acct-credit".into(),
        notes: String::new(),
    }
}

fn ledger(backend: &FixtureBackend) -> Vec<fgbudget_webui_model::Transaction> {
    now(backend.transactions(TransactionQuery::default(), everything()))
        .unwrap()
        .items
}

#[test]
fn fixture_suggest_answers_the_payees_usual_category_and_writes_nothing() {
    let backend = FixtureBackend::default();
    let before = ledger(&backend);
    // Fernhill Market is filed under Groceries every month.
    let saved = now(backend.suggest_for("tx-fernhill-4")).unwrap();
    assert_eq!(
        (
            saved.category_id.as_deref(),
            saved.category_name.as_deref(),
            saved.confidence,
            saved.reason.as_str()
        ),
        (
            Some("cat-groceries"),
            Some("Groceries"),
            Confidence::High,
            "Most Fernhill Market purchases are filed under Groceries"
        )
    );
    assert_eq!((saved.payee_id, saved.notes), (None, None));
    let typed = now(backend.suggest_draft(draft("fernhill market"))).unwrap();
    assert_eq!(typed.category_id.as_deref(), Some("cat-groceries"));
    assert_eq!(typed.payee_name.as_deref(), Some("Fernhill Market"));

    let unknown = now(backend.suggest_draft(draft("Unknown Vendor"))).unwrap();
    assert_eq!(
        (
            unknown.category_id,
            unknown.confidence,
            unknown.reason.as_str()
        ),
        (
            None,
            Confidence::Low,
            "The model found no category that fits"
        )
    );
    assert_eq!(ledger(&backend), before);
    assert!(
        now(backend.payees())
            .unwrap()
            .iter()
            .all(|payee| payee.name != "Unknown Vendor")
    );
}

#[test]
fn fixture_suggest_many_answers_each_row_or_says_why_not() {
    let backend = FixtureBackend::default();
    let ids = [
        "tx-fernhill-4",
        "tx-to-savings",
        "tx-nowhere",
        "tx-fernhill-4",
    ];
    let found = now(backend.suggest_many(ids.map(String::from).to_vec())).unwrap();
    let said: Vec<(&str, bool, Option<&str>)> = found
        .items
        .iter()
        .map(|item| {
            (
                item.id.as_str(),
                item.suggestion.is_some(),
                item.error.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("tx-fernhill-4", true, None),
            ("tx-to-savings", false, Some("not_applicable")),
            ("tx-nowhere", false, Some("not_found")),
        ]
    );
    assert!(matches!(
        now(backend.suggest_many(Vec::new())),
        Err(BackendError::Invalid(_))
    ));
    let many: Vec<String> = (0..21).map(|number| format!("tx-{number}")).collect();
    assert!(matches!(
        now(backend.suggest_many(many)),
        Err(BackendError::Invalid(_))
    ));
}

#[test]
fn fixture_suggest_refuses_what_cannot_be_asked_and_a_server_without_the_model() {
    let backend = FixtureBackend::default();
    assert_eq!(
        now(backend.suggest_for("tx-nowhere")),
        Err(BackendError::NotFound)
    );
    assert!(matches!(
        now(backend.suggest_for("tx-to-savings")),
        Err(BackendError::Invalid(_))
    ));
    assert!(matches!(
        now(backend.suggest_draft(draft("  "))),
        Err(BackendError::Invalid(_))
    ));
    // Asking changes nothing, so a sign-in that may only read may ask.
    let reader = FixtureBackend::read_only();
    assert!(now(reader.suggest_for("tx-fernhill-4")).is_ok());
    let off = FixtureBackend::without_features();
    assert_eq!(
        now(off.suggest_for("tx-fernhill-4")),
        Err(BackendError::FeatureDisabled)
    );
    assert_eq!(
        now(off.suggest_many(vec!["tx-fernhill-4".into()])),
        Err(BackendError::FeatureDisabled)
    );
}
