//! The fixture's paged lists: pages of two come to the whole list, as a server's would.
use super::now;
use crate::FixtureBackend;
use fgbudget_webui_model::{
    ActivityFilter, BackendError, InboxApi, InboxKindName, LogApi, LogFilter, Page, PageApi,
    PageRequest, PayeeApi, RuleApi, TransactionApi, TransactionQuery, inbox_window,
};

fn walk<T>(read: impl Fn(PageRequest) -> Result<Page<T>, BackendError>) -> Vec<T> {
    let mut items = Vec::new();
    let mut request = Some(PageRequest::first(2));
    while let Some(asked) = request {
        let page = read(asked.clone()).unwrap();
        assert!(page.items.len() <= 2);
        request = asked.following(&page);
        items.extend(page.items);
    }
    items
}

#[test]
fn fixture_pages_of_two_come_to_each_whole_list() {
    let backend = FixtureBackend::default();
    let all = TransactionQuery::default;
    let ledger = now(backend.transactions(all(), 1_000)).unwrap().items;
    let paged = walk(|page| now(backend.transactions_page(all(), page)));
    assert!(ledger.len() > 4 && paged == ledger);

    let mut payees = now(backend.payees()).unwrap();
    payees.sort_by_cached_key(|payee| (payee.name.to_lowercase(), payee.id.clone()));
    assert_eq!(walk(|page| now(backend.payees_page("", page))), payees);
    let rules = now(backend.rules()).unwrap();
    assert!(rules.is_sorted_by(|a, b| a.id <= b.id));
    assert_eq!(walk(|page| now(backend.rules_page("", page))), rules);
    let inbox = now(backend.inbox()).unwrap().items;
    assert_eq!(walk(|page| now(backend.inbox_page(None, page))), inbox);
    let duplicates = walk(|page| now(backend.inbox_page(Some(InboxKindName::Duplicate), page)));
    assert!(duplicates.len() < inbox.len());
    let log = now(backend.logs(LogFilter::default(), 1_000))
        .unwrap()
        .items;
    let paged = walk(|page| now(backend.logs_page(LogFilter::default(), page)));
    assert_eq!(paged, log);
    assert!(!walk(|page| now(backend.notices_page(false, page))).is_empty());
    assert!(!walk(|page| now(backend.bank_connections_page(page))).is_empty());
}

#[test]
fn fixture_pages_refuse_a_size_of_none_and_a_cursor_never_given() {
    let backend = FixtureBackend::default();
    let none = now(backend.payees_page("", PageRequest::first(0)));
    assert!(matches!(none, Err(BackendError::Invalid(_))));
    let unknown = PageRequest {
        size: None,
        after: Some("never given".into()),
    };
    let lost = now(backend.payees_page("", unknown));
    assert!(matches!(lost, Err(BackendError::Invalid(_))));
    let found = now(backend.payees_page("harbor", PageRequest::default())).unwrap();
    assert!(!found.items.is_empty() && found.next.is_none());
    let signed_out = FixtureBackend::read_only();
    assert!(now(signed_out.api_keys_page(PageRequest::default())).is_ok());
}

#[test]
fn fixture_inbox_window_holds_the_newest_items_and_says_whether_more_wait() {
    let backend = FixtureBackend::default();
    let whole = now(backend.inbox()).unwrap();
    assert!(whole.items.len() > 2);

    let all = now(inbox_window(&backend, 1_000)).unwrap();
    assert_eq!(
        (all.inbox.items.len(), all.has_more),
        (whole.items.len(), false)
    );
    assert_eq!(all.inbox.counts, whole.counts);
    assert_eq!(all.inbox.enabled, whole.enabled);

    let some = now(inbox_window(&backend, 2)).unwrap();
    assert_eq!(some.inbox.items.as_slice(), &whole.items[..2]);
    assert!(some.has_more && some.inbox.counts.total > 2);
}

#[test]
fn fixture_activity_runs_newest_first_and_narrows_by_kind_and_person() {
    let backend = FixtureBackend::default();
    let read =
        |filter: ActivityFilter| walk(|page| now(backend.activity_page(filter.clone(), page)));
    let all = read(ActivityFilter::default());
    assert!(all.len() > 50);
    assert!(
        all.windows(2)
            .all(|pair| pair[0].at >= pair[1].at && pair[0].id > pair[1].id)
    );
    let applied = read(ActivityFilter {
        action: Some("proposal.applied".into()),
        ..ActivityFilter::default()
    });
    assert!(
        !applied.is_empty()
            && applied
                .iter()
                .all(|entry| entry.action == "proposal.applied")
    );
    let alex = read(ActivityFilter {
        user_id: Some("user-alex".into()),
        ..ActivityFilter::default()
    });
    assert!(!alex.is_empty() && alex.len() < all.len());
    assert!(
        alex.iter()
            .all(|entry| entry.user.as_deref() == Some("Alex"))
    );
    let nobody = read(ActivityFilter {
        user_id: Some("user-nobody".into()),
        ..ActivityFilter::default()
    });
    assert!(nobody.is_empty());
}
