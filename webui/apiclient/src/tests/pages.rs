//! The paged lists: one request per call, `size` and `after` as given, the page as answered.
use fgbudget_webui_model::{
    ActivityFilter, BackendError, InboxKindName, LogFilter, LogLevel, PageApi, PageRequest,
    TransactionQuery,
};

use super::{Canned, now};
use crate::HttpBackend;

const EMPTY: &str = r#"{ "items": [], "next": null }"#;

fn page(size: Option<u32>, after: Option<&str>) -> PageRequest {
    PageRequest {
        size,
        after: after.map(str::to_owned),
    }
}

#[test]
fn pages_each_list_asks_its_page_route_once_with_size_and_after() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    for _ in 0..9 {
        wire.data(EMPTY);
    }
    wire.data(r#"{ "enabled": true, "waiting": false, "retry_after_secs": null, "items": [], "next": null }"#);
    let query = TransactionQuery {
        uncleared: true,
        ..TransactionQuery::default()
    };
    let filter = LogFilter {
        level: Some(LogLevel::Warn),
        text: " slow ".into(),
        since_ms: Some(1_000),
        until_ms: Some(2_000),
        oldest_first: true,
        ..LogFilter::default()
    };
    let after = Some("5~Alderp 1");
    assert!(now(backend.transactions_page(query, page(Some(2), None))).is_ok());
    assert!(now(backend.payees_page(" alder ", page(Some(2), after))).is_ok());
    assert!(now(backend.rules_page("", page(None, None))).is_ok());
    let receipts = Some(InboxKindName::Receipt);
    assert!(now(backend.inbox_page(receipts, page(Some(10), None))).is_ok());
    assert!(now(backend.notices_page(true, page(Some(5), None))).is_ok());
    assert!(now(backend.logs_page(filter, page(Some(5), Some("0~41")))).is_ok());
    let narrowed = ActivityFilter {
        action: Some("proposal.applied".into()),
        user_id: Some("user 1".into()),
    };
    assert!(now(backend.activity_page(narrowed, page(Some(5), Some("41")))).is_ok());
    assert!(now(backend.api_keys_page(page(Some(5), None))).is_ok());
    assert!(now(backend.bank_connections_page(page(None, None))).is_ok());
    let offered = now(backend.bank_accounts_page("conn 1", page(Some(3), None))).unwrap();
    assert!(offered.enabled && !offered.waiting && offered.next.is_none());
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/transactions?budget=b%201&uncleared=true&size=2 [tok] -",
            "GET /api/v1/payees/page?budget=b%201&search=alder&size=2&after=5~Alderp%201 [tok] -",
            "GET /api/v1/rules/page?budget=b%201 [tok] -",
            "GET /api/v1/inbox/page?budget=b%201&kind=receipt&size=10 [tok] -",
            "GET /api/v1/notices/page?unread=true&size=5 [tok] -",
            "GET /api/v1/logs/page?level=warn&text=slow&since=1000&until=2000&order=oldest&size=5&after=0~41 [tok] -",
            "GET /api/v1/activity/page?budget=b%201&action=proposal.applied&user=user%201&size=5&after=41 [tok] -",
            "GET /api/v1/api-keys/page?size=5 [tok] -",
            "GET /api/v1/bank-connections/page?budget=b%201 [tok] -",
            "GET /api/v1/bank-connections/conn%201/accounts/page?budget=b%201&size=3 [tok] -",
        ]
    );
}

#[test]
fn pages_a_page_carries_its_items_and_next_and_a_refused_size_is_invalid() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.data(
        r#"{ "items": [{ "id": "p 1", "name": "Alder Bakery", "transaction_count": 2,
  "last_used": "2026-11-14", "rule_category_name": null }], "next": "12~Alder Bakeryp 1" }"#,
    )
    .refusal(400, "invalid", "size is 1 to 500");
    let first = PageRequest::first(1);
    let found = now(backend.payees_page("", first.clone())).unwrap();
    assert_eq!(found.items[0].name, "Alder Bakery");
    let following = first.following(&found).unwrap();
    assert_eq!(following.after.as_deref(), Some("12~Alder Bakeryp 1"));
    assert_eq!(following.size, Some(1));
    let refused = now(backend.payees_page("", PageRequest::first(501)));
    assert!(matches!(refused, Err(BackendError::Invalid(_))));
}
