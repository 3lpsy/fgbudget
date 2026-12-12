//! The bulk calls on the pretend server: what they change, what they skip and the undo.
use super::{everything, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BulkAction, BulkInput, InboxApi, InboxBulkAction, InboxBulkInput, InboxKind, TransactionApi,
    TransactionQuery,
};

#[test]
fn fixture_bulk_categorize_skips_transfers_and_restore_puts_the_fields_back() {
    let backend = FixtureBackend::default();
    let rows = now(backend.transactions(TransactionQuery::default(), everything()))
        .unwrap()
        .items;
    let plain: Vec<_> = rows
        .iter()
        .filter(|row| !row.is_transfer() && !row.is_split() && !row.reconciled)
        .take(3)
        .collect();
    let transfer = rows.iter().find(|row| row.is_transfer()).unwrap();
    let target = rows.iter().find_map(|row| row.category_id.clone()).unwrap();
    let mut ids: Vec<String> = plain.iter().map(|row| row.id.clone()).collect();
    ids.push(transfer.id.clone());
    ids.push("no-such-id".into());
    let input = BulkInput {
        ids,
        filter: None,
        action: BulkAction::SetCategory {
            category_id: Some(target.clone()),
        },
    };
    let done = now(backend.bulk_transactions(input)).unwrap();
    assert_eq!(done.applied, 3);
    let reasons: Vec<&str> = done.skipped.iter().map(|row| row.reason.as_str()).collect();
    assert_eq!(reasons, ["transfer", "not_found"]);
    assert_eq!(done.previous.len(), 3);
    let undo = BulkInput {
        ids: Vec::new(),
        filter: None,
        action: BulkAction::Restore {
            rows: done.previous.clone(),
        },
    };
    assert_eq!(now(backend.bulk_transactions(undo)).unwrap().applied, 3);
    let after = now(backend.transactions(TransactionQuery::default(), everything()))
        .unwrap()
        .items;
    for before in plain {
        let now_row = after.iter().find(|row| row.id == before.id).unwrap();
        assert_eq!(now_row.category_id, before.category_id);
    }
}

#[test]
fn fixture_bulk_inbox_files_categorize_items_and_skips_the_other_kinds() {
    let backend = FixtureBackend::default();
    let inbox = now(backend.inbox()).unwrap();
    let ids: Vec<String> = inbox.items.iter().map(|item| item.id.clone()).collect();
    let open = inbox
        .items
        .iter()
        .filter(|item| matches!(item.kind, InboxKind::Categorize { .. }))
        .count();
    let category_id = inbox
        .items
        .iter()
        .find_map(|item| item.sure_suggestion().map(|s| s.category_id.clone()))
        .unwrap();
    let input = InboxBulkInput {
        ids,
        action: InboxBulkAction::Categorize {
            category_id,
            always: false,
        },
    };
    let done = now(backend.bulk_inbox(input)).unwrap();
    assert_eq!(done.applied as usize, open);
    assert!(done.skipped.iter().all(|row| row.reason == "wrong_kind"));
    assert_eq!(done.counts.categorize, 0);
    assert_eq!(done.counts.total as usize, inbox.items.len() - open);
}
