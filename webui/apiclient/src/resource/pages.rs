use async_trait::async_trait;
use fgbudget_webui_model::{
    Activity, ActivityFilter, ApiKey, BankConnection, InboxItem, InboxKindName, LogEntry,
    LogFilter, Notice, Page, PageApi, PageRequest, Payee, ProviderAccountPage, Rule, Transaction,
    TransactionQuery,
};

use super::transactions::register;
use crate::Transport;
use crate::client::{HttpBackend, Outcome};
use crate::query::{Query, segment};

/// The two pairs every paged list reads: how many, and where the page before ended.
pub(super) fn paged(path: Query, page: &PageRequest) -> Query {
    path.with_some("size", page.size.map(|size| size.to_string()))
        .with_some("after", page.after.as_deref())
}

/// A filter's text as the query carries it: nothing when it is blank.
fn typed(value: &str) -> Option<&str> {
    Some(value.trim()).filter(|text| !text.is_empty())
}

/// One request per call: the page asked for and nothing behind it.
#[async_trait(?Send)]
impl<T: Transport> PageApi for HttpBackend<T> {
    async fn transactions_page(
        &self,
        query: TransactionQuery,
        page: PageRequest,
    ) -> Outcome<Page<Transaction>> {
        let path = register(self.scoped("/transactions"), &query);
        self.get(paged(path, &page)).await
    }

    async fn payees_page(&self, search: &str, page: PageRequest) -> Outcome<Page<Payee>> {
        let path = self.scoped("/payees/page");
        let path = path.with_some("search", typed(search));
        self.get(paged(path, &page)).await
    }

    async fn rules_page(&self, search: &str, page: PageRequest) -> Outcome<Page<Rule>> {
        let path = self.scoped("/rules/page");
        let path = path.with_some("search", typed(search));
        self.get(paged(path, &page)).await
    }

    async fn inbox_page(
        &self,
        kind: Option<InboxKindName>,
        page: PageRequest,
    ) -> Outcome<Page<InboxItem>> {
        let path = self.scoped("/inbox/page");
        let path = path.with_some("kind", kind.map(InboxKindName::as_str));
        self.get(paged(path, &page)).await
    }

    async fn notices_page(&self, unread_only: bool, page: PageRequest) -> Outcome<Page<Notice>> {
        let path = self.plain("/notices/page");
        let path = path.with_some("unread", unread_only.then_some("true"));
        self.get(paged(path, &page)).await
    }

    async fn logs_page(&self, filter: LogFilter, page: PageRequest) -> Outcome<Page<LogEntry>> {
        let path = self
            .plain("/logs/page")
            .with_some("level", filter.level.map(|level| level.as_str()))
            .with_some("text", typed(&filter.text))
            .with_some("request_id", typed(&filter.request_id))
            .with_some("since", filter.since_ms.map(|at| at.to_string()))
            .with_some("until", filter.until_ms.map(|at| at.to_string()))
            .with_some("order", filter.oldest_first.then_some("oldest"));
        self.get(paged(path, &page)).await
    }

    async fn activity_page(
        &self,
        filter: ActivityFilter,
        page: PageRequest,
    ) -> Outcome<Page<Activity>> {
        let path = self
            .scoped("/activity/page")
            .with_some("action", filter.action.as_deref())
            .with_some("user", filter.user_id.as_deref());
        self.get(paged(path, &page)).await
    }

    async fn active_api_keys_page(&self, page: PageRequest) -> Outcome<Page<ApiKey>> {
        let path = self.plain("/api-keys/page").with("active", "true");
        self.get(paged(path, &page)).await
    }

    async fn api_keys_page(&self, page: PageRequest) -> Outcome<Page<ApiKey>> {
        self.get(paged(self.plain("/api-keys/page"), &page)).await
    }

    async fn bank_connections_page(&self, page: PageRequest) -> Outcome<Page<BankConnection>> {
        let path = self.scoped("/bank-connections/page");
        self.get(paged(path, &page)).await
    }

    async fn bank_accounts_page(
        &self,
        connection_id: &str,
        page: PageRequest,
    ) -> Outcome<ProviderAccountPage> {
        let path = format!("/bank-connections/{}/accounts/page", segment(connection_id));
        self.get(paged(self.scoped(&path).long(), &page)).await
    }
}
