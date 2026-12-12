//! The three merge routes: what goes out, and what the documented answers become.
use fgbudget_webui_model::{BackendError, MergeKind, MergeSource, Merged, TransactionApi};

use super::{Canned, now};
use crate::HttpBackend;

fn transaction(id: &str, merged: &str) -> String {
    format!(
        r#"{{ "id": "{id}", "date": "2026-11-13", "account_id": "acct-credit",
  "account_name": "Credit card", "payee_id": "payee-7", "payee_name": "Saffron Table",
  "category_id": null, "category_name": null, "amount": -6400, "notes": "", "cleared": true,
  "reconciled": false, "imported": true, "pending": false, "transfer_account_id": null,
  "transfer_account_name": null, "splits": [], "needs_category": true{merged} }}"#
    )
}

#[test]
fn apiclient_merge_routes_go_out_as_api_md_writes_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    let twin = transaction("txn-2", "");
    wire.data(&format!(
        r#"{{ "items": [ {{ "transaction": {twin}, "source": "phone", "score": 96,
  "amount_off": 0, "days_apart": 1, "counterpart": false }} ] }}"#
    ));
    let found = now(backend.merge_candidates("txn/1")).unwrap();
    let first = &found.items[0];
    assert_eq!(
        (first.source, first.score, first.days_apart),
        (MergeSource::Phone, 96, 1)
    );
    assert_eq!(
        (first.transaction.id.as_str(), first.transaction.merged),
        ("txn-2", None)
    );

    wire.data(&transaction(
        "txn/1",
        r#", "merged": { "count": 2, "can_split": false }"#,
    ));
    let merged = now(backend.merge_transactions("txn/1", "txn-2")).unwrap();
    let standing = Merged {
        count: 2,
        can_split: false,
        kind: MergeKind::Merge,
    };
    assert_eq!(merged.merged, Some(standing));

    wire.data(&format!(r#"{{ "kept": null, "restored": {twin} }}"#));
    let apart = now(backend.split_apart("txn/1")).unwrap();
    assert_eq!((apart.kept, apart.restored.id.as_str()), (None, "txn-2"));

    wire.refusal(409, "conflict", "Unlock it in an Actual client first");
    assert_eq!(
        now(backend.split_apart("txn/1")),
        Err(BackendError::Conflict(
            "Unlock it in an Actual client first".into()
        ))
    );
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/transactions/txn%2F1/merge-candidates?budget=b%201 [tok] -",
            r#"POST /api/v1/transactions/txn%2F1/merge?budget=b%201 [tok] {"data":{"other_id":"txn-2"}}"#,
            "POST /api/v1/transactions/txn%2F1/split-apart?budget=b%201 [tok] -",
            "POST /api/v1/transactions/txn%2F1/split-apart?budget=b%201 [tok] -",
        ]
    );
}

#[test]
fn transfer_confirmation_retains_peer_identity_and_sends_the_selected_account_and_row() {
    use fgbudget_webui_model::ConfirmTransfer;
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    wire.data(r#"{ "items": [] }"#);
    assert!(
        now(backend.transfer_candidates("tx/in"))
            .unwrap()
            .items
            .is_empty()
    );
    wire.data(&transaction(
        "tx/in",
        r#", "transfer_transaction_id": "tx/out""#,
    ));
    let payment = now(backend.confirm_transfer(
        "tx/in",
        ConfirmTransfer {
            account_id: "checking".into(),
            other_id: Some("tx/out".into()),
            category_id: None,
        },
    ))
    .unwrap();
    let peer = payment.transfer_transaction_id.unwrap();
    wire.data(&transaction(&peer, ""));
    assert_eq!(now(backend.transaction(&peer)).unwrap().id, "tx/out");
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/transactions/tx%2Fin/transfer-candidates?budget=b%201 [tok] -",
            r#"POST /api/v1/transactions/tx%2Fin/confirm-transfer?budget=b%201 [tok] {"data":{"account_id":"checking","other_id":"tx/out","category_id":null}}"#,
            "GET /api/v1/transactions/tx%2Fout?budget=b%201 [tok] -",
        ]
    );
}
