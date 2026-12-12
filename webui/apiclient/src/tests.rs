//! The mapping, against the JSON `docs/internal/API.md` quotes: what goes on the wire for a
//! call, and what a canned answer becomes.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::task::{Context, Poll, Waker};

use async_trait::async_trait;
use fgbudget_webui_model::{
    AccountApi, ApiKeyInput, BackendError, BudgetApi, CategoryApi, CloseAccountInput, HoldInput,
    LogApi, LogFilter, LogLevel, MergePayeesInput, MonthApi, MonthCategoryPatch, NoticeApi,
    NoticeSeverity, PayeeApi, SessionApi, SettingsApi, TransactionApi, TransactionQuery,
};

use crate::{
    ApiRequest, ApiResponse, Handover, HttpBackend, Transport, handover, is_sign_in_pending,
};

mod bridge;
mod categories;
mod failure;
mod mail;
mod merges;
mod pages;
mod proposals;
mod recurring;
mod reference;
mod session;

/// Answers each request with the next canned reply and records what was sent:
/// `METHOD path [token] body`.
#[derive(Default)]
struct Canned {
    replies: RefCell<VecDeque<(u16, String)>>,
    sent: RefCell<Vec<String>>,
}

#[async_trait(?Send)]
impl Transport for &Canned {
    async fn send(&self, request: ApiRequest) -> Result<ApiResponse, String> {
        self.sent.borrow_mut().push(format!(
            "{} {} [{}] {}",
            request.method.as_str(),
            request.path,
            request.token.as_deref().unwrap_or("-"),
            request.body.as_deref().unwrap_or("-"),
        ));
        let (status, body) = self.replies.borrow_mut().pop_front().ok_or("offline")?;
        Ok(ApiResponse { status, body })
    }
}

impl Canned {
    fn reply(&self, status: u16, body: &str) -> &Self {
        self.replies.borrow_mut().push_back((status, body.into()));
        self
    }

    fn data(&self, data: &str) -> &Self {
        self.reply(
            200,
            &format!(r#"{{"data":{data},"errors":null,"paginator":null}}"#),
        )
    }

    fn refusal(&self, status: u16, code: &str, message: &str) -> &Self {
        let body = format!(
            r#"{{"data":null,"errors":{{"request":[{{"code":"{code}","message":"{message}"}}]}},"paginator":null}}"#
        );
        self.reply(status, &body)
    }

    fn sent(&self) -> Vec<String> {
        self.sent.borrow().clone()
    }
}

/// Canned answers never wait, so one poll finishes any call.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

const SESSION: &str = r#"{ "user": { "id": "user-sam", "display_name": "Sam" }, "role": "admin",
  "budget": { "id": "budget-home", "name": "Home" },
  "budgets": [{ "id": "budget-home", "name": "Home",
                "owner": { "id": "user-sam", "display_name": "Sam" }, "is_default": true },
              { "id": "b 1", "name": "Cabin",
                "owner": { "id": "user-sam", "display_name": "Sam" }, "is_default": false }],
  "can_write": true }"#;

#[test]
fn every_call_carries_the_token_and_data_calls_name_the_chosen_budget() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok").with_budget("b 1");
    wire.data(SESSION).data("[]").data("[]").data("null");
    let session = now(backend.session()).unwrap();
    assert_eq!(session.budget.unwrap().name, "Cabin");
    assert!(now(backend.budgets()).unwrap().is_empty());
    assert!(now(backend.accounts()).unwrap().is_empty());
    let patch = MonthCategoryPatch {
        budgeted: Some(95_000),
        carryover: None,
    };
    now(backend.update_month_category("2026-11".parse().unwrap(), "cat/x", patch)).unwrap();
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/session [tok] -",
            "GET /api/v1/budgets [tok] -",
            "GET /api/v1/accounts?budget=b%201 [tok] -",
            r#"PATCH /api/v1/months/2026-11/categories/cat%2Fx?budget=b%201 [tok] {"data":{"budgeted":95000}}"#,
        ]
    );
}

#[test]
fn the_added_endpoints_go_out_as_api_md_writes_them() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    for _ in 0..6 {
        wire.data("null");
    }
    let november = "2026-11".parse().unwrap();
    now(backend.hold_for_next_month(november, HoldInput { amount: 30_000 })).unwrap();
    now(backend.reset_hold(november)).unwrap();
    now(backend.delete_category("cat-dining", Some("cat-groceries"))).unwrap();
    now(backend.delete_category_group("group-fun", None)).unwrap();
    let close = CloseAccountInput {
        transfer_account_id: Some("acct-checking".into()),
    };
    now(backend.close_account("acct-savings", close)).unwrap();
    let merge = MergePayeesInput {
        payee_ids: vec!["payee-2".into()],
    };
    now(backend.merge_payees("payee-1", merge)).unwrap();
    assert_eq!(
        wire.sent(),
        [
            r#"PUT /api/v1/months/2026-11/hold [-] {"data":{"amount":30000}}"#,
            "DELETE /api/v1/months/2026-11/hold [-] -",
            "DELETE /api/v1/categories/cat-dining?move_to=cat-groceries [-] -",
            "DELETE /api/v1/category-groups/group-fun [-] -",
            r#"POST /api/v1/accounts/acct-savings/close [-] {"data":{"transfer_account_id":"acct-checking"}}"#,
            r#"POST /api/v1/payees/payee-1/merge [-] {"data":{"payee_ids":["payee-2"]}}"#,
        ]
    );
}

#[test]
fn refusals_sort_as_the_error_table_says() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    let cases = [
        (400, "invalid", BackendError::Invalid("Enter a name".into())),
        (403, "unauthorized", BackendError::Forbidden),
        (404, "exists", BackendError::NotFound),
        (409, "unique", BackendError::Conflict("Enter a name".into())),
        (
            429,
            "rate_limited",
            BackendError::Unavailable("Enter a name".into()),
        ),
        (
            503,
            "unavailable",
            BackendError::Unavailable("Enter a name".into()),
        ),
        (
            500,
            "panic",
            BackendError::Unavailable("Enter a name".into()),
        ),
    ];
    for (status, code, expected) in cases {
        wire.refusal(status, code, "Enter a name");
        assert_eq!(now(backend.payees()), Err(expected), "{status}");
    }
    // A refusal filed under a part of the input still reads as the same error everywhere,
    // except for the one write that shows it beside that part.
    let named = r#"{"data":null,"errors":{"FGBUDGET_LISTEN":[{"code":"invalid","message":"invalid FGBUDGET_LISTEN"}]}}"#;
    wire.reply(400, named);
    assert_eq!(
        now(backend.payees()),
        Err(BackendError::Invalid("invalid FGBUDGET_LISTEN".into()))
    );
    wire.reply(400, named);
    let input = fgbudget_webui_model::ServerConfigInput {
        revision: 0,
        changes: [("FGBUDGET_LISTEN".to_owned(), Some("nowhere".to_owned()))].into(),
    };
    assert_eq!(
        now(backend.update_server_config(input)),
        Err(BackendError::InvalidField {
            field: "FGBUDGET_LISTEN".into(),
            message: "invalid FGBUDGET_LISTEN".into(),
        })
    );
    // Something in between answered: no envelope, or a page where JSON should be.
    wire.reply(502, "<html>Bad Gateway</html>");
    assert_eq!(
        now(backend.payees()),
        Err(BackendError::Unavailable(
            "The server could not do that (error 502). Try again".into()
        ))
    );
    wire.reply(200, "<html>Sign in</html>");
    assert!(matches!(
        now(backend.payees()),
        Err(BackendError::Unavailable(_))
    ));
    wire.data("null");
    assert!(matches!(
        now(backend.payees()),
        Err(BackendError::Unavailable(_))
    ));
    assert!(matches!(
        now(backend.payees()),
        Err(BackendError::Unavailable(_))
    ));
}

// `with_token` is a client outside a browser: it names its credential in every call.
#[test]
fn a_401_anywhere_forgets_the_token() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok");
    wire.refusal(401, "unauthenticated", "Sign in")
        .refusal(401, "unauthenticated", "Sign in");
    assert_eq!(now(backend.accounts()), Err(BackendError::Unauthenticated));
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    assert_eq!(
        wire.sent(),
        ["GET /api/v1/accounts [tok] -", "GET /api/v1/session [-] -"]
    );
}

#[test]
fn signing_out_forgets_the_token_even_when_the_server_does_not_answer() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_token("tok");
    assert!(now(backend.sign_out()).is_err());
    wire.refusal(401, "unauthenticated", "Sign in");
    let _ = now(backend.session());
    assert_eq!(
        wire.sent(),
        ["POST /api/v1/sign-out [tok] -", "GET /api/v1/session [-] -"]
    );
}

#[test]
fn a_remembered_budget_that_is_gone_falls_back_to_the_default() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("old");
    wire.data(SESSION).data("[]");
    assert_eq!(
        now(backend.session()).unwrap().budget.unwrap().id,
        "budget-home"
    );
    now(backend.category_groups()).unwrap();
    backend.open_budget("b 1");
    wire.data(SESSION).data("[]");
    assert_eq!(
        now(backend.session()).unwrap().budget.unwrap().name,
        "Cabin"
    );
    now(backend.category_groups()).unwrap();
    // Nobody has a budget: nothing is open, and data calls name none.
    wire.data(
        r#"{ "user": { "id": "user-ada", "display_name": "Ada" }, "role": "basic",
  "budget": null, "budgets": [], "can_write": true }"#,
    );
    assert!(now(backend.session()).unwrap().budget.is_none());
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/session [-] -",
            "GET /api/v1/category-groups?budget=budget-home [-] -",
            "GET /api/v1/session [-] -",
            "GET /api/v1/category-groups?budget=b%201 [-] -",
            "GET /api/v1/session [-] -",
        ]
    );
}

#[test]
fn an_offered_key_is_taken_only_by_a_development_server() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_offered("fgb_dev");
    wire.data(r#"{ "version": "0.1.0", "dev_mode": true }"#)
        .reply(204, "")
        .data(SESSION);
    assert!(now(backend.session()).is_ok());

    let strict = Canned::default();
    let backend = HttpBackend::new(&strict).with_offered("fgb_dev");
    strict
        .data(r#"{ "version": "0.1.0" }"#)
        .refusal(401, "unauthenticated", "Sign in");
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    // The key is asked about once and never sent to a server that is not a development one.
    // A development server is sent it once, to trade for the cookie.
    strict.refusal(401, "unauthenticated", "Sign in");
    let _ = now(backend.session());
    assert_eq!(
        (wire.sent(), strict.sent()),
        (
            vec![
                "GET /api/v1/about [-] -".to_owned(),
                "POST /api/v1/session/cookie [fgb_dev] -".to_owned(),
                "GET /api/v1/session [-] -".to_owned()
            ],
            vec![
                "GET /api/v1/about [-] -".to_owned(),
                "GET /api/v1/session [-] -".to_owned(),
                "GET /api/v1/session [-] -".to_owned()
            ]
        )
    );
}

#[test]
fn the_callback_hands_over_a_session_and_any_other_page_only_offers_a_key() {
    let signed_in = handover("/openid-cb", "?token=abc.DEF-1_2~", "", true);
    assert!(signed_in == Some(Handover::SignedIn("abc.DEF-1_2~".into())));
    let offered = handover("/accounts", "?as=x", "#token=fgb_key", false);
    assert!(offered == Some(Handover::Offered("fgb_key".into())));
    for query in ["", "?token=", "?token=a b", "?token=a&x=1", "?other=abc"] {
        assert!(
            handover("/openid-cb", query, "#token=abc", true).is_none(),
            "{query}"
        );
    }
    // A token in another page's query is nobody's handover, and one too long is not a token.
    assert!(handover("/", "?token=abc", "", true).is_none());
    assert!(handover("/", "", &format!("#token={}", "a".repeat(513)), true).is_none());
}

#[test]
fn a_callback_this_tab_did_not_begin_signs_nobody_in() {
    // A link someone else sends, with their own session in it.
    assert!(handover("/openid-cb", "?token=theirs", "", false).is_none());
    let now = 1_800_000_000_000.0;
    let began = |millis: f64| is_sign_in_pending(Some(millis.to_string().as_str()), now);
    assert!(began(now - 1_000.0) && began(now - 9.0 * 60_000.0));
    assert!(!began(now - 11.0 * 60_000.0), "a sign-in begun long ago");
    assert!(!began(now + 60_000.0), "a start in the future");
    assert!(!is_sign_in_pending(None, now) && !is_sign_in_pending(Some("soon"), now));
}

const TRANSACTION: &str = r#"{ "id": "tx-1", "date": "2026-11-16", "account_id": "acct-credit",
  "account_name": "Credit card", "payee_id": null, "payee_name": "Lantern Cafe",
  "category_id": "cat-dining", "category_name": "Dining out", "amount": -1250, "notes": "",
  "cleared": false, "reconciled": false, "pending": false, "transfer_account_id": null,
  "transfer_account_name": null, "splits": [], "needs_category": false }"#;

fn page(count: usize, next: Option<&str>) -> String {
    let items = vec![TRANSACTION; count].join(",");
    let next = next.map_or("null".to_owned(), |cursor| format!(r#""{cursor}""#));
    format!(r#"{{"data":{{"items":[{items}],"next":{next}}},"errors":null,"paginator":null}}"#)
}

#[test]
fn transactions_are_asked_for_by_size_and_the_cursor_says_whether_more_exist() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    let query = TransactionQuery {
        account_id: Some("acct-credit".into()),
        search: " cafe & bar ".into(),
        uncategorized: true,
        from: Some("2026-11-01".parse().unwrap()),
        ..Default::default()
    };
    wire.reply(200, &page(2, Some("c1")));
    let first = now(backend.transactions(query, 2)).unwrap();
    assert_eq!((first.items.len(), first.has_more), (2, true));
    assert_eq!(
        first.next.as_deref(),
        Some("c1"),
        "the cursor reads on from there"
    );
    assert_eq!(first.items[0].amount, -1_250);

    // Past one request's size the client follows the cursor until it has what was asked for.
    wire.reply(200, &page(500, Some("c2")))
        .reply(200, &page(3, None));
    let long = now(backend.transactions(TransactionQuery::default(), 700)).unwrap();
    assert_eq!((long.items.len(), long.has_more), (503, false));
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/transactions?account_id=acct-credit&search=cafe%20%26%20bar&uncategorized=true&from=2026-11-01&size=2 [-] -",
            "GET /api/v1/transactions?size=500 [-] -",
            "GET /api/v1/transactions?size=200&after=c2 [-] -",
        ]
    );
}

#[test]
fn keys_are_listed_live_only_and_minted_through_the_envelope() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    let key = |id: i64, revoked: &str| {
        format!(
            r#"{{ "id": {id}, "name": "Home dashboard", "prefix": "fgb_4c1e", "read_only": true,
  "created_at": 1760000000, "last_used_at": 1763290000, "revoked_at": {revoked} }}"#
        )
    };
    wire.data(&format!(r#"{{"items":[{}],"next":"7"}}"#, key(7, "null")));
    wire.data(&format!(r#"{{"items":[{}],"next":null}}"#, key(5, "null")));
    let keys = now(backend.api_keys()).unwrap();
    assert_eq!(keys.iter().map(|key| key.id).collect::<Vec<_>>(), [7, 5]);
    wire.reply(
        201,
        &format!(
            r#"{{"data":{{"key":{},"secret":"fgb_secret"}},"errors":null,"paginator":null}}"#,
            key(8, "null")
        ),
    );
    let input = ApiKeyInput {
        name: "Journey script".into(),
        read_only: true,
    };
    assert_eq!(
        now(backend.create_api_key(input)).unwrap().secret,
        "fgb_secret"
    );
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/api-keys/page?active=true [-] -",
            "GET /api/v1/api-keys/page?active=true&after=7 [-] -",
            r#"POST /api/v1/api-keys [-] {"data":{"name":"Journey script","read_only":true}}"#,
        ]
    );
}

const NOTICE: &str = r#"{ "id": 4, "severity": "error", "source": "bank-sync",
  "code": "bank-sync-failed", "message": "The bank sync failed", "budget_id": "b",
  "detail": { "status": 503 }, "count": 3, "first_seen_at": 1763000000,
  "last_seen_at": 1763290000, "is_read": false }"#;

#[test]
fn the_notices_feed_asks_for_one_more_and_marks_by_id() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_budget("b");
    wire.data(&format!("[{NOTICE},{NOTICE}]"))
        .data(r#"{ "unread": 2 }"#)
        .data("null")
        .data("null");
    let feed = now(backend.notices(true, 1)).unwrap();
    assert_eq!(feed.items.len(), 1);
    assert!(feed.has_more);
    assert_eq!(feed.items[0].severity, NoticeSeverity::Error);
    assert_eq!(
        feed.items[0].detail,
        Some(serde_json::json!({ "status": 503 }))
    );
    assert_eq!(now(backend.unread_notices()).unwrap().unread, 2);
    now(backend.mark_notice_read(4)).unwrap();
    now(backend.dismiss_notice(4)).unwrap();
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/notices?size=2&unread=true [-] -",
            "GET /api/v1/notices/unread-count [-] -",
            "POST /api/v1/notices/4/read [-] -",
            "POST /api/v1/notices/4/dismiss [-] -",
        ]
    );
}

#[test]
fn the_log_is_narrowed_in_the_query_and_refused_to_a_basic_user() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.data(
        r#"[{ "seq": 9, "at_ms": 1763290000123, "level": "warn", "target": "fgbudget_router",
  "message": "slow request", "request_id": "req-1", "fields": { "elapsed_ms": 1420 } }]"#,
    )
    .refusal(403, "unauthorized", "Admins only");
    let filter = LogFilter {
        level: Some(LogLevel::Warn),
        text: " slow request ".into(),
        ..LogFilter::default()
    };
    let log = now(backend.logs(filter, 100)).unwrap();
    assert!(!log.has_more);
    assert_eq!(log.items[0].level, LogLevel::Warn);
    assert_eq!(log.items[0].fields["elapsed_ms"], 1420);
    assert_eq!(
        now(backend.logs(LogFilter::default(), 100)),
        Err(BackendError::Forbidden)
    );
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/logs?size=101&level=warn&text=slow%20request [-] -",
            "GET /api/v1/logs?size=101 [-] -",
        ]
    );
}

#[test]
fn status_and_rum_config_read_what_the_server_says_of_itself() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.data(
        r#"{ "worker_enabled": true, "bank_sync_enabled": false,
  "ai_categorization_enabled": false, "ai_model": null, "tracing_enabled": false,
  "rum_enabled": false, "jobs": [{ "name": "declared", "enabled": true, "running": false,
  "last_run_at": 1763290000, "last_ok": true, "next_run_at": null }] }"#,
    )
    .data(r#"{ "rum": null }"#)
    .data(
        r#"{ "rum": { "site": "", "organization": "org", "client_token": "public",
  "service": "fgbudget", "env": "test", "version": "0.1.0", "session_sample_rate": 100,
  "tracing_enabled": true } }"#,
    );
    let status = now(backend.status()).unwrap();
    assert_eq!(status.jobs[0].last_ok, Some(true));
    assert_eq!(now(backend.rum_config()).unwrap().rum, None);
    let rum = now(backend.rum_config()).unwrap().rum.unwrap();
    assert_eq!(rum.organization, "org");
    assert!(rum.tracing_enabled);
    assert_eq!(rum.source_revision, None);
    assert_eq!(
        wire.sent(),
        [
            "GET /api/v1/status [-] -",
            "GET /api/v1/rum-config [-] -",
            "GET /api/v1/rum-config [-] -"
        ]
    );
}

#[test]
fn can_manage_is_read_per_budget_and_follows_the_open_one() {
    const SHARED: &str = r#"{ "user": { "id": "user-bo", "display_name": "Bo" }, "role": "basic",
  "budget": { "id": "budget-own", "name": "Own" },
  "budgets": [{ "id": "budget-own", "name": "Own",
                "owner": { "id": "user-bo", "display_name": "Bo" }, "is_default": true,
                "can_manage": true },
              { "id": "budget-shared", "name": "Shared",
                "owner": { "id": "user-sam", "display_name": "Sam" }, "is_default": false,
                "can_manage": false }],
  "can_write": true }"#;
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire);
    wire.data(SHARED);
    // The default: its short form says nothing of managing, its listed entry does.
    let own = now(backend.session()).unwrap();
    assert_eq!(own.budget.as_ref().unwrap().id, "budget-own");
    assert!(own.is_manager());
    backend.open_budget("budget-shared");
    wire.data(SHARED);
    let shared = now(backend.session()).unwrap();
    assert_eq!(shared.budget.as_ref().unwrap().id, "budget-shared");
    assert!(!shared.is_manager());

    wire.data(
        r#"[{ "id": "budget-own", "name": "Own", "is_default": true, "can_manage": true,
              "owner": { "id": "user-bo", "display_name": "Bo" } },
            { "id": "budget-old", "name": "Old", "is_default": false,
              "owner": { "id": "user-sam", "display_name": "Sam" } }]"#,
    );
    let listed = now(backend.budgets()).unwrap();
    // A server that does not say is taken to mean no.
    let flags: Vec<bool> = listed.iter().map(|budget| budget.can_manage).collect();
    assert_eq!(flags, [true, false]);
}
