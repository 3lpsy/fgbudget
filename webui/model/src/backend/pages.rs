use async_trait::async_trait;

use super::Outcome;
use crate::{
    Activity, ActivityFilter, ApiKey, BankConnection, InboxItem, InboxKindName, LogEntry,
    LogFilter, Notice, Page, PageRequest, Payee, ProviderAccountPage, Rule, Transaction,
    TransactionQuery,
};

/// The lists that grow, one page at a time: each call is one request for one page, and a
/// page's `next` reads the one behind it. A row added between two reads is neither shown
/// twice nor makes another row go missing.
#[async_trait(?Send)]
pub trait PageApi {
    /// Newest first, as `TransactionApi::transactions` orders them.
    async fn transactions_page(
        &self,
        query: TransactionQuery,
        page: PageRequest,
    ) -> Outcome<Page<Transaction>>;
    /// By name without regard to case. A blank `search` narrows nothing.
    async fn payees_page(&self, search: &str, page: PageRequest) -> Outcome<Page<Payee>>;
    /// By id. `search` looks in a rule's two sentences.
    async fn rules_page(&self, search: &str, page: PageRequest) -> Outcome<Page<Rule>>;
    /// The waiting items, newest first, of one kind when `kind` is given.
    async fn inbox_page(
        &self,
        kind: Option<InboxKindName>,
        page: PageRequest,
    ) -> Outcome<Page<InboxItem>>;
    /// Most recently seen first.
    async fn notices_page(&self, unread_only: bool, page: PageRequest) -> Outcome<Page<Notice>>;
    /// Newest first, or oldest first when the filter says so. Admins only.
    async fn logs_page(&self, filter: LogFilter, page: PageRequest) -> Outcome<Page<LogEntry>>;
    /// What features did to the budget, newest first, narrowed by `filter`.
    async fn activity_page(
        &self,
        filter: ActivityFilter,
        page: PageRequest,
    ) -> Outcome<Page<Activity>>;
    /// The caller's keys, newest first, revoked ones included.
    async fn active_api_keys_page(&self, page: PageRequest) -> Outcome<Page<ApiKey>>;
    async fn api_keys_page(&self, page: PageRequest) -> Outcome<Page<ApiKey>>;
    /// Oldest first.
    async fn bank_connections_page(&self, page: PageRequest) -> Outcome<Page<BankConnection>>;
    /// The accounts a bank offers, by name.
    async fn bank_accounts_page(
        &self,
        connection_id: &str,
        page: PageRequest,
    ) -> Outcome<ProviderAccountPage>;
}
