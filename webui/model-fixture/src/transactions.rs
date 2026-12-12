//! Transactions: the reads and writes of the transaction API.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::state::Outcome;
use fgbudget_webui_model::{
    BackendError, BulkDone, BulkInput, Id, Listing, MergeCandidates, SplitApart, Suggested,
    SuggestionDraft, Suggestions, Transaction, TransactionApi, TransactionInput, TransactionQuery,
    TransactionSummary,
};

#[async_trait(?Send)]
impl TransactionApi for FixtureBackend {
    async fn transaction(&self, id: &str) -> Outcome<Transaction> {
        self.read(|state| state.transaction_by_id(id).ok_or(BackendError::NotFound))
    }

    async fn transfer_candidates(&self, id: &str) -> Outcome<MergeCandidates> {
        self.read(|state| state.transfer_candidates(id))
    }

    async fn confirm_transfer(
        &self,
        id: &str,
        input: fgbudget_webui_model::ConfirmTransfer,
    ) -> Outcome<Transaction> {
        self.write(|state| state.confirm_transfer(id, input))
    }

    async fn transactions(
        &self,
        query: TransactionQuery,
        limit: u32,
    ) -> Outcome<Listing<Transaction>> {
        self.read(|state| {
            let id_of = |row: &Transaction| row.id.clone();
            Ok(crate::pages::listing(&state.register(&query), limit, id_of))
        })
    }

    async fn transaction_summary(&self, query: TransactionQuery) -> Outcome<TransactionSummary> {
        self.read(|state| Ok(state.transaction_summary(&query)))
    }

    async fn create_transaction(&self, input: TransactionInput) -> Outcome<Transaction> {
        self.write(|state| state.create_transaction(input))
    }

    async fn update_transaction(&self, id: &str, input: TransactionInput) -> Outcome<Transaction> {
        self.write(|state| state.update_transaction(id, input))
    }

    async fn ignored_transactions(
        &self,
        page: fgbudget_webui_model::PageRequest,
    ) -> Outcome<fgbudget_webui_model::Page<fgbudget_webui_model::IgnoredTransaction>> {
        self.read(|state| {
            crate::pages::cut(
                state
                    .ignored
                    .iter()
                    .rev()
                    .map(|row| row.summary.clone())
                    .collect(),
                &page,
                |row| row.id.clone(),
            )
        })
    }

    async fn ignore_transaction(&self, budget: &str, id: &str) -> Outcome {
        self.change_ignored(budget, |state| state.ignore(id))
    }

    async fn restore_transaction(&self, budget: &str, id: &str) -> Outcome {
        self.change_ignored(budget, |state| state.restore(id))
    }

    async fn delete_transaction(&self, id: &str) -> Outcome {
        self.write(|state| state.delete_transaction(id))
    }

    async fn merge_candidates(&self, id: &str) -> Outcome<MergeCandidates> {
        self.read(|state| state.merge_candidates(id))
    }

    async fn merge_transactions(&self, id: &str, other_id: &str) -> Outcome<Transaction> {
        self.write(|state| state.merge_transactions(id, other_id))
    }

    async fn link_transfer(&self, id: &str, other_id: &str) -> Outcome<Transaction> {
        self.write(|state| state.link_transfer(id, other_id))
    }

    async fn split_apart(&self, id: &str) -> Outcome<SplitApart> {
        self.write(|state| state.split_apart(id))
    }

    async fn bulk_transactions(&self, input: BulkInput) -> Outcome<BulkDone> {
        self.write(|state| state.bulk_transactions(input))
    }

    // Asking is no write: a sign-in that may only read may ask, while the feature is on.
    async fn suggest_for(&self, id: &str) -> Outcome<Suggested> {
        self.read(|state| self.ensure_feature().and_then(|()| state.suggest_for(id)))
    }

    async fn suggest_draft(&self, draft: SuggestionDraft) -> Outcome<Suggested> {
        self.read(|state| {
            self.ensure_feature()
                .and_then(|()| state.suggest_draft(&draft))
        })
    }

    async fn suggest_many(&self, ids: Vec<Id>) -> Outcome<Suggestions> {
        self.read(|state| {
            self.ensure_feature()
                .and_then(|()| state.suggest_many(&ids))
        })
    }
}
