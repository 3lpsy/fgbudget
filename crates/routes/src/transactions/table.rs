use fgbudget_route_table::{Protocol, Route, Routes};
use fgbudget_wire::api::{
    TRANSACTION, TRANSACTION_BULK, TRANSACTION_CONFIRM_TRANSFER, TRANSACTION_DETAILS,
    TRANSACTION_DRAFT_SUGGESTION, TRANSACTION_LINK_TRANSFER, TRANSACTION_MERGE,
    TRANSACTION_MERGE_CANDIDATES, TRANSACTION_SPLIT_APART, TRANSACTION_SUGGESTION,
    TRANSACTION_SUGGESTIONS, TRANSACTION_SUMMARY, TRANSACTION_TRANSFER_CANDIDATES, TRANSACTIONS,
};

use super::merges::{
    confirm_transfer, link_transfer, merge, merge_candidates, split_apart, transfer_candidates,
};
use super::rows::{bulk, delete, details, get, list, post, put, put_details, summary};
use super::suggest::{suggest, suggest_draft, suggest_many};

pub(crate) fn routes() -> Vec<Route> {
    Routes::new(Protocol::Api)
        .read(TRANSACTIONS, list)
        .post(TRANSACTIONS, post)
        .post(TRANSACTION_BULK, bulk)
        // A model answers these, and its own timeout is longer than a quick request's.
        .ask(TRANSACTION_SUGGESTION, suggest)
        .long()
        .ask(TRANSACTION_DRAFT_SUGGESTION, suggest_draft)
        .long()
        .ask(TRANSACTION_SUGGESTIONS, suggest_many)
        .long()
        .read(TRANSACTION_SUMMARY, summary)
        .read(TRANSACTION, get)
        .put(TRANSACTION, put)
        .delete(TRANSACTION, delete)
        .read(TRANSACTION_DETAILS, details)
        .put(TRANSACTION_DETAILS, put_details)
        .read(TRANSACTION_TRANSFER_CANDIDATES, transfer_candidates)
        .post(TRANSACTION_CONFIRM_TRANSFER, confirm_transfer)
        .read(TRANSACTION_MERGE_CANDIDATES, merge_candidates)
        .post(TRANSACTION_MERGE, merge)
        .post(TRANSACTION_SPLIT_APART, split_apart)
        .post(TRANSACTION_LINK_TRANSFER, link_transfer)
        .done()
}
