//! The lists read a page at a time. A cursor here is the id of the page's last row.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::observe::is_matching;
use crate::observe_seed::recent_log;
use crate::seed_activity::recent_activity;
use crate::state::Outcome;
use fgbudget_webui_model::{
    Activity, ActivityFilter, ApiKey, BackendError, BankConnection, InboxItem, InboxKind,
    InboxKindName, Listing, LogEntry, LogFilter, Notice, Page, PageApi, PageRequest, Payee,
    ProviderAccountPage, Rule, Transaction, TransactionQuery,
};

/// What a server answers when the request names no size.
const DEFAULT_SIZE: u32 = 50;
/// The most a server lets one page hold.
const MAX_SIZE: u32 = 500;

/// The empty page of a list while its feature is off; a size no server allows is refused.
pub(super) fn nothing<T>(page: &PageRequest) -> Outcome<Page<T>> {
    let first = PageRequest {
        size: page.size,
        after: None,
    };
    cut(Vec::new(), &first, |_: &T| String::new())
}

/// The part of `all` a request asks for, as a server cuts it: after the row the cursor names.
pub(super) fn cut<T>(
    all: Vec<T>,
    page: &PageRequest,
    id_of: impl Fn(&T) -> String,
) -> Outcome<Page<T>> {
    let size = page.size.unwrap_or(DEFAULT_SIZE);
    if !(1..=MAX_SIZE).contains(&size) {
        return Err(BackendError::invalid("size is 1 to 500"));
    }
    let size = usize::try_from(size).unwrap_or(usize::MAX);
    let start = match &page.after {
        Some(after) => {
            let place = all.iter().position(|row| id_of(row) == *after);
            place.ok_or_else(|| BackendError::invalid("after is not a page's next"))? + 1
        }
        None => 0,
    };
    let has_more = all.len() > start.saturating_add(size);
    let items: Vec<T> = all.into_iter().skip(start).take(size).collect();
    let next = items.last().filter(|_| has_more).map(id_of);
    Ok(Page { items, next })
}

/// The first `limit` of `all` and, while more follow, the cursor `cut` reads on from.
pub(super) fn listing<T: Clone>(all: &[T], limit: u32, id_of: impl Fn(&T) -> String) -> Listing<T> {
    let mut listing = Listing::first(all, limit);
    listing.next = listing.items.last().filter(|_| listing.has_more).map(id_of);
    listing
}

fn is_found(needle: &str, texts: &[&str]) -> bool {
    let needle = needle.trim().to_lowercase();
    needle.is_empty()
        || texts
            .iter()
            .any(|text| text.to_lowercase().contains(&needle))
}

fn is_kind(item: &InboxItem, kind: InboxKindName) -> bool {
    matches!(
        (&item.kind, kind),
        (InboxKind::Categorize { .. }, InboxKindName::Categorize)
            | (InboxKind::Receipt { .. }, InboxKindName::Receipt)
            | (InboxKind::Duplicate { .. }, InboxKindName::Duplicate)
    )
}

#[async_trait(?Send)]
impl PageApi for FixtureBackend {
    async fn transactions_page(
        &self,
        query: TransactionQuery,
        page: PageRequest,
    ) -> Outcome<Page<Transaction>> {
        self.read(|state| cut(state.register(&query), &page, |row| row.id.clone()))
    }

    async fn payees_page(&self, search: &str, page: PageRequest) -> Outcome<Page<Payee>> {
        self.read(|state| {
            let mut payees = state.payee_views();
            payees.retain(|payee| is_found(search, &[&payee.name]));
            payees.sort_by_cached_key(|payee| (payee.name.to_lowercase(), payee.id.clone()));
            cut(payees, &page, |row| row.id.clone())
        })
    }

    async fn rules_page(&self, search: &str, page: PageRequest) -> Outcome<Page<Rule>> {
        self.read(|state| {
            let mut rules = state.rule_views();
            rules.retain(|rule| is_found(search, &[&rule.summary, &rule.outcome]));
            cut(rules, &page, |row| row.id.clone())
        })
    }

    async fn inbox_page(
        &self,
        kind: Option<InboxKindName>,
        page: PageRequest,
    ) -> Outcome<Page<InboxItem>> {
        self.read(|state| {
            let mut items = state.inbox_view().items;
            items.retain(|item| kind.is_none_or(|kind| is_kind(item, kind)));
            cut(items, &page, |row| row.id.clone())
        })
    }

    async fn notices_page(&self, unread_only: bool, page: PageRequest) -> Outcome<Page<Notice>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        let mut shown = self.notices.borrow().clone();
        shown.retain(|notice| !unread_only || !notice.is_read);
        cut(shown, &page, |row| row.id.to_string())
    }

    async fn logs_page(&self, filter: LogFilter, page: PageRequest) -> Outcome<Page<LogEntry>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        if self.is_empty_server {
            return nothing(&page);
        }
        let mut shown = recent_log();
        shown.retain(|entry| is_matching(entry, &filter));
        if !filter.oldest_first {
            shown.reverse();
        }
        cut(shown, &page, |row| row.seq.to_string())
    }

    async fn activity_page(
        &self,
        filter: ActivityFilter,
        page: PageRequest,
    ) -> Outcome<Page<Activity>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        if self.is_empty_server {
            return nothing(&page);
        }
        let is_kept = |user_id: Option<&str>, entry: &Activity| {
            filter
                .action
                .as_deref()
                .is_none_or(|action| entry.action == action)
                && filter
                    .user_id
                    .as_deref()
                    .is_none_or(|wanted| user_id == Some(wanted))
        };
        let shown = recent_activity().into_iter();
        let shown = shown.filter(|(user_id, entry)| is_kept(*user_id, entry));
        let shown: Vec<Activity> = shown.map(|(_, entry)| entry).collect();
        cut(shown, &page, |row| row.id.to_string())
    }

    async fn active_api_keys_page(&self, page: PageRequest) -> Outcome<Page<ApiKey>> {
        self.ensure_signed_in()?;
        let keys = self
            .keys
            .borrow()
            .iter()
            .rev()
            .filter(|key| key.revoked_at.is_none())
            .cloned()
            .collect();
        cut(keys, &page, |row| row.id.to_string())
    }

    async fn api_keys_page(&self, page: PageRequest) -> Outcome<Page<ApiKey>> {
        self.ensure_signed_in()?;
        let keys = self.keys.borrow().iter().rev().cloned().collect();
        cut(keys, &page, |row| row.id.to_string())
    }

    async fn bank_connections_page(&self, page: PageRequest) -> Outcome<Page<BankConnection>> {
        self.read(|state| cut(state.bank_connection_views(), &page, |row| row.id.clone()))
    }

    async fn bank_accounts_page(
        &self,
        connection_id: &str,
        page: PageRequest,
    ) -> Outcome<ProviderAccountPage> {
        let is_on = self.has_features;
        self.read(|state| {
            let mut offered = match is_on {
                true => state.bank_accounts(connection_id)?.accounts,
                false => Vec::new(),
            };
            offered.sort_by_cached_key(|row| (row.name.to_lowercase(), row.external_id.clone()));
            let shown = cut(offered, &page, |row| row.external_id.clone())?;
            Ok(ProviderAccountPage {
                enabled: is_on,
                waiting: false,
                retry_after_secs: None,
                items: shown.items,
                next: shown.next,
            })
        })
    }
}
