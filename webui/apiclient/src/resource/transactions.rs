use async_trait::async_trait;
use fgbudget_webui_model::{
    BulkDone, BulkInput, ConfirmTransfer, Id, Listing, MergeCandidates, MergeInput, PageApi,
    SplitApart, Suggested, SuggestionDraft, Suggestions, SuggestionsInput, Transaction,
    TransactionApi, TransactionInput, TransactionQuery, TransactionSummary, read_listing,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::{Query, segment};
use crate::{Method, Transport};

pub(super) fn narrowed(path: Query, query: &TransactionQuery) -> Query {
    let flag = |is_set: bool| is_set.then_some("true");
    let search = Some(query.search.trim()).filter(|text| !text.is_empty());
    path.with_some("account_id", query.account_id.as_deref())
        .with_some("category_id", query.category_id.as_deref())
        .with_some("category_group_id", query.category_group_id.as_deref())
        .with_some("payee_id", query.payee_id.as_deref())
        .with_some("search", search)
        .with_some("uncategorized", flag(query.uncategorized))
        .with_some("uncleared", flag(query.uncleared))
        .with_some("from", query.from.map(|date| date.to_string()))
        .with_some("to", query.to.map(|date| date.to_string()))
}

pub(super) fn register(path: Query, query: &TransactionQuery) -> Query {
    let ordered = query.sort != Default::default() || query.direction != Default::default();
    narrowed(path, query)
        .with_some("sort", ordered.then(|| query.sort.as_str()))
        .with_some("direction", ordered.then(|| query.direction.as_str()))
}

#[async_trait(?Send)]
impl<T: Transport> TransactionApi for HttpBackend<T> {
    async fn transaction(&self, id: &str) -> Outcome<Transaction> {
        self.get(self.scoped(&format!("/transactions/{}", segment(id))))
            .await
    }

    async fn transfer_candidates(&self, id: &str) -> Outcome<MergeCandidates> {
        let path = format!("/transactions/{}/transfer-candidates", segment(id));
        self.get(self.scoped(&path)).await
    }

    async fn confirm_transfer(&self, id: &str, input: ConfirmTransfer) -> Outcome<Transaction> {
        let path = format!("/transactions/{}/confirm-transfer", segment(id));
        self.send(Method::Post, self.scoped(&path), &input).await
    }

    async fn transactions(
        &self,
        query: TransactionQuery,
        limit: u32,
    ) -> Outcome<Listing<Transaction>> {
        read_listing(limit, |page| self.transactions_page(query.clone(), page)).await
    }

    async fn transaction_summary(&self, query: TransactionQuery) -> Outcome<TransactionSummary> {
        let path = narrowed(self.scoped("/transactions/summary"), &query);
        self.get(path).await
    }

    async fn create_transaction(&self, input: TransactionInput) -> Outcome<Transaction> {
        self.send(Method::Post, self.scoped("/transactions"), &input)
            .await
    }

    async fn update_transaction(&self, id: &str, input: TransactionInput) -> Outcome<Transaction> {
        let path = format!("/transactions/{}", segment(id));
        self.send(Method::Put, self.scoped(&path), &input).await
    }

    async fn ignored_transactions(
        &self,
        page: fgbudget_webui_model::PageRequest,
    ) -> Outcome<fgbudget_webui_model::Page<fgbudget_webui_model::IgnoredTransaction>> {
        let path = super::pages::paged(self.scoped("/transactions/ignored"), &page);
        self.get(path).await
    }
    async fn ignore_transaction(&self, budget: &str, id: &str) -> Outcome {
        let path = format!("/transactions/{}/ignore", segment(id));
        self.bare(Method::Post, self.plain(&path).with("budget", budget))
            .await
    }
    async fn restore_transaction(&self, budget: &str, id: &str) -> Outcome {
        let path = format!("/transactions/{}/restore", segment(id));
        self.bare(Method::Post, self.plain(&path).with("budget", budget))
            .await
    }
    async fn delete_transaction(&self, id: &str) -> Outcome {
        let path = format!("/transactions/{}", segment(id));
        self.bare(Method::Delete, self.scoped(&path)).await
    }

    async fn merge_candidates(&self, id: &str) -> Outcome<MergeCandidates> {
        let path = format!("/transactions/{}/merge-candidates", segment(id));
        self.get(self.scoped(&path)).await
    }

    async fn merge_transactions(&self, id: &str, other_id: &str) -> Outcome<Transaction> {
        let path = format!("/transactions/{}/merge", segment(id));
        let input = MergeInput {
            other_id: other_id.to_owned(),
        };
        self.send(Method::Post, self.scoped(&path), &input).await
    }

    async fn link_transfer(&self, id: &str, other_id: &str) -> Outcome<Transaction> {
        let path = format!("/transactions/{}/link-transfer", segment(id));
        let input = MergeInput {
            other_id: other_id.to_owned(),
        };
        self.send(Method::Post, self.scoped(&path), &input).await
    }

    async fn split_apart(&self, id: &str) -> Outcome<SplitApart> {
        let path = format!("/transactions/{}/split-apart", segment(id));
        self.ask(Method::Post, self.scoped(&path)).await
    }

    async fn bulk_transactions(&self, input: BulkInput) -> Outcome<BulkDone> {
        let path = self.scoped("/transactions/bulk");
        self.send(Method::Post, path, &input).await
    }

    async fn suggest_for(&self, id: &str) -> Outcome<Suggested> {
        let path = format!("/transactions/{}/suggestion", segment(id));
        self.ask(Method::Post, self.scoped(&path).long()).await
    }

    async fn suggest_draft(&self, draft: SuggestionDraft) -> Outcome<Suggested> {
        let path = self.scoped("/transactions/suggestion").long();
        self.send(Method::Post, path, &draft).await
    }

    async fn suggest_many(&self, ids: Vec<Id>) -> Outcome<Suggestions> {
        let path = self.scoped("/transactions/suggestions").long();
        self.send(Method::Post, path, &SuggestionsInput { ids })
            .await
    }
}
