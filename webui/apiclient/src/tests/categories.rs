//! The Categories page's routes: what goes out, and what the documented answers become.
use fgbudget_webui_model::{
    CategoryApi, CategoryMove, GroupMove, TransactionApi, TransactionQuery,
};

use super::{Canned, now};
use crate::HttpBackend;

#[test]
fn apiclient_category_routes_go_out_as_api_md_writes_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b 1");
    wire.data("null").data("null");
    let to = CategoryMove {
        group_id: "group-fun".into(),
        before_id: Some("cat-hobbies".into()),
    };
    now(backend.move_category("cat/x", to)).unwrap();
    now(backend.move_category_group("group-fun", GroupMove::default())).unwrap();
    wire.data(
        r#"{ "month": "2026-11", "categories": [ { "category_id": "cat-rent", "month_count": 1,
  "total_count": 6, "declared": true } ], "declared_group_ids": ["group-bills"] }"#,
    );
    let november = "2026-11".parse().unwrap();
    let usage = now(backend.category_usage(november)).unwrap();
    assert_eq!(usage.of("cat-rent").map(|used| used.month_count), Some(1));
    wire.data(r#"[ { "month": "2026-11", "budgeted": 90000, "spent": 87000 } ]"#);
    let history = now(backend.category_history("cat-rent", "2025-12".parse().unwrap(), november));
    assert_eq!(history.unwrap()[0].spent, 87_000);
    wire.data(
        r#"[ { "payee_id": "payee-1", "payee_name": "Fernhill Market", "count": 9, "amount": -61200 } ]"#,
    );
    let from = Some("2026-11-01".parse().unwrap());
    let top = now(backend.category_top_payees("cat-rent", from, None)).unwrap();
    assert_eq!((top[0].count, top[0].amount), (9, -61_200));
    wire.data(r#"{ "count": 12, "amount": -87000 }"#);
    let query = TransactionQuery {
        category_id: Some("cat-rent".into()),
        payee_id: Some("payee-1".into()),
        from,
        ..Default::default()
    };
    let summary = now(backend.transaction_summary(query)).unwrap();
    assert_eq!((summary.count, summary.amount), (12, -87_000));
    wire.data(r#"[ { "month": "2026-11", "budgeted": 120000, "spent": 101500 } ]"#);
    let history =
        now(backend.category_group_history("group/bills", "2025-12".parse().unwrap(), november));
    assert_eq!(history.unwrap()[0].budgeted, 120_000);
    wire.data(r#"{ "count": 3, "amount": -4100 }"#);
    let query = TransactionQuery {
        category_group_id: Some("group-bills".into()),
        ..Default::default()
    };
    let summary = now(backend.transaction_summary(query)).unwrap();
    assert_eq!((summary.count, summary.amount), (3, -4100));
    assert_eq!(
        wire.sent(),
        [
            r#"POST /api/v1/categories/cat%2Fx/move?budget=b%201 [-] {"data":{"group_id":"group-fun","before_id":"cat-hobbies"}}"#,
            r#"POST /api/v1/category-groups/group-fun/move?budget=b%201 [-] {"data":{"before_id":null}}"#,
            "GET /api/v1/category-usage?budget=b%201&month=2026-11 [-] -",
            "GET /api/v1/categories/cat-rent/history?budget=b%201&from=2025-12&to=2026-11 [-] -",
            "GET /api/v1/categories/cat-rent/top-payees?budget=b%201&from=2026-11-01 [-] -",
            "GET /api/v1/transactions/summary?budget=b%201&category_id=cat-rent&payee_id=payee-1&from=2026-11-01 [-] -",
            "GET /api/v1/category-groups/group%2Fbills/history?budget=b%201&from=2025-12&to=2026-11 [-] -",
            "GET /api/v1/transactions/summary?budget=b%201&category_group_id=group-bills [-] -",
        ]
    );
}
