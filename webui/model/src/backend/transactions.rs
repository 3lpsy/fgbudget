use async_trait::async_trait;

use super::Outcome;
use crate::{
    BulkDone, BulkInput, ConfirmTransfer, Id, Listing, MergeCandidates, SplitApart, Suggested,
    SuggestionDraft, Suggestions, Transaction, TransactionInput, TransactionQuery,
    TransactionSummary,
};

#[async_trait(?Send)]
pub trait TransactionApi {
    async fn transaction(&self, id: &str) -> Outcome<Transaction>;
    async fn transfer_candidates(&self, id: &str) -> Outcome<MergeCandidates>;
    async fn confirm_transfer(&self, id: &str, input: ConfirmTransfer) -> Outcome<Transaction>;
    /// The newest `limit` transactions that match.
    async fn transactions(
        &self,
        query: TransactionQuery,
        limit: u32,
    ) -> Outcome<Listing<Transaction>>;
    /// The count and the sum of everything `query` lists, however long the list.
    async fn transaction_summary(&self, query: TransactionQuery) -> Outcome<TransactionSummary>;
    async fn create_transaction(&self, input: TransactionInput) -> Outcome<Transaction>;
    async fn update_transaction(&self, id: &str, input: TransactionInput) -> Outcome<Transaction>;
    async fn ignored_transactions(
        &self,
        page: crate::PageRequest,
    ) -> Outcome<crate::Page<crate::IgnoredTransaction>>;
    async fn ignore_transaction(&self, budget: &str, id: &str) -> Outcome;
    async fn restore_transaction(&self, budget: &str, id: &str) -> Outcome;
    async fn delete_transaction(&self, id: &str) -> Outcome;
    /// What may be the same purchase as `id`, likeliest first.
    async fn merge_candidates(&self, id: &str) -> Outcome<MergeCandidates>;
    /// Merges `other_id` into `id`, which keeps its id, and answers it as it is now.
    async fn merge_transactions(&self, id: &str, other_id: &str) -> Outcome<Transaction>;
    /// Links `id` and `other_id`, two plain rows of two accounts, as the halves of one transfer.
    async fn link_transfer(&self, id: &str, other_id: &str) -> Outcome<Transaction>;
    /// Undoes the newest merge or link standing on `id`.
    async fn split_apart(&self, id: &str) -> Outcome<SplitApart>;
    /// One change to many transactions in one write. Rows it cannot apply to are skipped.
    async fn bulk_transactions(&self, input: BulkInput) -> Outcome<BulkDone>;
    /// Asks the model for a category for a saved transaction. Nothing is written.
    async fn suggest_for(&self, id: &str) -> Outcome<Suggested>;
    /// The same for a form that is not saved yet.
    async fn suggest_draft(&self, draft: SuggestionDraft) -> Outcome<Suggested>;
    /// The same for several transactions, one answer or reason each, in the order sent.
    async fn suggest_many(&self, ids: Vec<Id>) -> Outcome<Suggestions>;
}
