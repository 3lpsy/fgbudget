//! The client against a fake SimpleFIN server on loopback. Every bank, account and amount here
//! is invented.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::RawQuery;
use axum::http::header::AUTHORIZATION;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::NaiveDate;

use crate::{
    AccessUrl, AccountSet, AccountsQuery, AmountError, Client, DateRange, Decimal, InputError,
    Limits, MappingError, MappingOptions, NoticeScope, ProtocolVersion, ServerError, SetupToken,
    SimplefinError, map_account,
};

const USER: &str = "demo-user";
const PASSWORD: &str = "s3cret/pass word";
const DAY: i64 = 86_400;

const V1_BODY: &str = r#"{
  "errors": ["Connection to Harbor Credit Union may need attention"],
  "accounts": [{
    "org": {"domain": "harbor.example.test", "name": "Harbor Credit Union",
            "sfin-url": "https://sfin.harbor.example.test"},
    "id": "ACT-1", "name": "Everyday Checking", "currency": "USD",
    "balance": "1204.50", "available-balance": "1100.00", "balance-date": 1700000500,
    "transactions": [
      {"id": "T-1", "posted": 1700000000, "transacted_at": 1699900000, "amount": "-12.34",
       "description": "POS 4417 PELICAN GROCERY", "payee": "Pelican Grocery", "memo": "card 4417"},
      {"id": "T-2", "posted": 0, "transacted_at": 1700090000, "amount": "-5", "pending": true,
       "description": "  LANTERN COFFEE  ", "extra": {"category": "food"}}
    ]
  }]
}"#;

const V2_BODY: &str = r#"{
  "errlist": [
    {"code": "con.auth", "msg": "Sign in to Harbor Credit Union again", "conn_id": "CON-1"},
    {"code": "act.unheard", "msg": "Line one\u0007\nline two", "account_id": "ACT-9"}
  ],
  "errors": ["Sign in to Harbor Credit Union again", "Too many requests"],
  "connections": [{"conn_id": "CON-1", "name": "Harbor Credit Union - Robin",
                   "org_id": "ORG-1", "sfin_url": "https://sfin.harbor.example.test"}],
  "accounts": [{"id": "ACT-1", "name": "Savings", "conn_id": "CON-1", "currency": "USD",
                "balance": "100.23", "balance-date": 1700000500}]
}"#;

type Log = Arc<Mutex<Vec<String>>>;

async fn serve(app: Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

fn is_authorized(headers: &HeaderMap) -> bool {
    let expected = format!("Basic {}", STANDARD.encode(format!("{USER}:{PASSWORD}")));
    headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) == Some(expected.as_str())
}

/// A server whose `/simplefin/accounts` logs each query string and answers through `answer`.
async fn accounts_server<F>(answer: F) -> (SocketAddr, Log)
where
    F: Fn(&str) -> (StatusCode, String) + Clone + Send + Sync + 'static,
{
    let log = Log::default();
    let seen = log.clone();
    let handler = move |headers: HeaderMap, RawQuery(query): RawQuery| {
        let query = query.unwrap_or_default();
        let answer = if is_authorized(&headers) {
            answer(&query)
        } else {
            (StatusCode::FORBIDDEN, String::new())
        };
        seen.lock().unwrap().push(query);
        async move { answer }
    };
    let address = serve(Router::new().route("/simplefin/accounts", get(handler))).await;
    (address, log)
}

fn access(address: SocketAddr) -> AccessUrl {
    // The password is percent-encoded, as a URL must carry it.
    AccessUrl::parse(&format!(
        "http://{USER}:s3cret%2Fpass%20word@{address}/simplefin"
    ))
    .unwrap()
}

fn client(limits: Limits) -> Client {
    Client::new(reqwest::Client::new(), limits).unwrap()
}

fn token(claim_url: &str) -> String {
    STANDARD.encode(claim_url)
}

#[tokio::test]
async fn a_token_is_claimed_once_and_yields_the_access_url() {
    let claims = Arc::new(Mutex::new(0_u32));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let count = claims.clone();
    let claim = move || {
        let mut count = count.lock().unwrap();
        *count += 1;
        let answer = if *count == 1 {
            let url = format!("http://{USER}:s3cret%2Fpass%20word@{address}/simplefin\n");
            (StatusCode::OK, url)
        } else {
            (StatusCode::FORBIDDEN, "Forbidden".to_owned())
        };
        async move { answer }
    };
    let app = Router::new().route("/claim/{token}", post(claim));
    tokio::spawn(async move { axum::serve(listener, app).await });

    // Pasted with a line break and without its padding.
    let mut pasted = token(&format!("http://{address}/claim/ONE-TIME"));
    pasted = pasted.trim_end_matches('=').to_owned();
    pasted.insert(10, '\n');
    let setup = SetupToken::parse(&pasted).unwrap();

    let client = client(Limits::default());
    let claimed = client.claim(&setup).await.unwrap();
    assert_eq!(claimed, access(address));
    assert!(claimed.expose_secret().starts_with("http://demo-user:"));

    let again = client.claim(&setup).await;
    assert!(
        matches!(again, Err(SimplefinError::ClaimRefused)),
        "{again:?}"
    );
    assert_eq!(*claims.lock().unwrap(), 2);
}

#[tokio::test]
async fn a_fetch_sends_the_filters_and_reads_a_version_1_answer() {
    let (address, log) = accounts_server(|_| (StatusCode::OK, V1_BODY.to_owned())).await;
    let range = DateRange::new(1_699_000_000, 1_700_100_000).unwrap();
    let query = AccountsQuery::transactions(range)
        .with_pending(true)
        .with_accounts(["ACT-1", "ACT 2"])
        .unwrap()
        .with_version(ProtocolVersion::V1);

    let set = client(Limits::default())
        .accounts(&access(address), &query)
        .await
        .unwrap();

    assert_eq!(
        *log.lock().unwrap(),
        [
            "start-date=1699000000&end-date=1700100000&pending=1&account=ACT-1&account=ACT+2&version=1"
        ]
    );
    let account = &set.accounts[0];
    assert_eq!(account.name, "Everyday Checking");
    assert_eq!(account.balance.minor_units(2), Ok(120_450));
    assert_eq!(
        account.available_balance.unwrap().minor_units(2),
        Ok(110_000)
    );
    assert_eq!(account.balance_date, 1_700_000_500);
    let org = account.org.as_ref().unwrap();
    assert_eq!(org.name.as_deref(), Some("Harbor Credit Union"));
    assert_eq!(account.transactions.len(), 2);
    assert!(!account.transactions[0].is_pending());
    assert!(account.transactions[1].is_pending());
    assert_eq!(account.transactions[0].memo.as_deref(), Some("card 4417"));
    assert!(account.transactions[1].extra.is_some());

    let notices = set.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].scope, NoticeScope::General);
    assert_eq!(
        notices[0].message,
        "Connection to Harbor Credit Union may need attention"
    );
}

#[tokio::test]
async fn the_errors_of_a_version_2_answer_are_data_beside_the_accounts() {
    let (address, log) = accounts_server(|_| (StatusCode::OK, V2_BODY.to_owned())).await;
    let set = client(Limits::default())
        .accounts(&access(address), &AccountsQuery::balances())
        .await
        .unwrap();

    assert_eq!(*log.lock().unwrap(), ["balances-only=1"]);
    assert_eq!(set.accounts.len(), 1);
    assert_eq!(set.accounts[0].conn_id.as_deref(), Some("CON-1"));
    assert_eq!(set.connections[0].org_id, "ORG-1");

    let notices = set.notices();
    assert_eq!(notices.len(), 3);
    assert!(notices[0].is_auth());
    assert_eq!(notices[0].scope, NoticeScope::Connection);
    assert_eq!(notices[0].conn_id.as_deref(), Some("CON-1"));
    // An unknown subcode is still an account notice, and control characters are gone.
    assert_eq!(notices[1].scope, NoticeScope::Account);
    assert!(!notices[1].is_auth() && !notices[1].is_retry_later());
    assert_eq!(notices[1].message, "Line one  line two");
    // The deprecated list repeats the first message; it is shown once.
    assert_eq!(notices[2].message, "Too many requests");
    assert_eq!(notices[2].code, None);
    assert_eq!(set.codes(), ["con.auth", "act.unheard"]);
}

#[test]
fn an_answers_codes_are_each_kept_once_and_never_free_text() {
    let error = |code: &str| ServerError {
        code: code.to_owned(),
        msg: String::new(),
        conn_id: None,
        account_id: None,
    };
    let set = AccountSet {
        errors: Vec::new(),
        errlist: [
            "gen.api",
            "con.auth",
            "gen.api",
            "Sign in again",
            "",
            "act.failed",
        ]
        .map(error)
        .to_vec(),
        connections: Vec::new(),
        accounts: Vec::new(),
    };
    assert_eq!(set.codes(), ["gen.api", "con.auth", "act.failed"]);
    assert_eq!(set.first_code(), Some("gen.api"));
}

#[tokio::test]
async fn a_recent_fetch_sends_no_dates_and_leaves_pending_out() {
    let (address, log) = accounts_server(|_| (StatusCode::OK, V2_BODY.to_owned())).await;
    client(Limits::default())
        .accounts(&access(address), &AccountsQuery::recent())
        .await
        .unwrap();
    assert_eq!(*log.lock().unwrap(), [""]);
}

fn window_body(query: &str) -> (StatusCode, String) {
    // Each window answers one transaction of its own and one, T-shared, that every window has.
    let start: i64 = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("start-date="))
        .unwrap()
        .parse()
        .unwrap();
    let body = format!(
        r#"{{"errors": ["Slow down"], "accounts": [{{
            "id": "ACT-1", "name": "Checking", "currency": "USD",
            "balance": "{start}.00", "balance-date": {start},
            "transactions": [
              {{"id": "T-shared", "posted": 5, "amount": "{start}", "description": "shared"}},
              {{"id": "T-{start}", "posted": {start}, "amount": "-1.00", "description": "own"}}
            ]}}]}}"#
    );
    (StatusCode::OK, body)
}

#[tokio::test]
async fn a_long_range_is_split_into_consecutive_windows_and_joined() {
    let (address, log) = accounts_server(window_body).await;
    let start = 1_000 * DAY;
    let range = DateRange::new(start, start + 200 * DAY).unwrap();
    let set = client(Limits::default())
        .accounts(&access(address), &AccountsQuery::transactions(range))
        .await
        .unwrap();

    let expected: Vec<String> = [(0, 90), (90, 180), (180, 200)]
        .iter()
        .map(|(from, to)| {
            format!(
                "start-date={}&end-date={}",
                start + from * DAY,
                start + to * DAY
            )
        })
        .collect();
    assert_eq!(*log.lock().unwrap(), expected);

    // One account, the newest balance, each transaction once, ordered by `posted`.
    assert_eq!(set.accounts.len(), 1);
    let account = &set.accounts[0];
    let last = start + 180 * DAY;
    assert_eq!(account.balance.minor_units(2), Ok(last * 100));
    let ids: Vec<&str> = account.transactions.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), 4);
    assert_eq!(ids[0], "T-shared");
    assert_eq!(ids[3], format!("T-{last}"));
    assert_eq!(account.transactions[0].amount.minor_units(0), Ok(last));
    assert_eq!(set.errors, ["Slow down"]);
}

#[tokio::test]
async fn a_range_needing_too_many_requests_is_refused_before_any_is_made() {
    let (address, log) = accounts_server(window_body).await;
    let limits = Limits {
        max_range_days: 30,
        max_windows: 2,
        ..Limits::default()
    };
    let range = DateRange::new(0, 61 * DAY).unwrap();
    let answer = client(limits)
        .accounts(&access(address), &AccountsQuery::transactions(range))
        .await;
    assert!(
        matches!(
            answer,
            Err(SimplefinError::Input(InputError::RangeTooLong {
                needed: 3,
                max: 2
            }))
        ),
        "{answer:?}"
    );
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn refusals_and_unreadable_answers_are_distinct_errors() {
    let by_account = |query: &str| match query {
        "account=revoked" => (StatusCode::FORBIDDEN, String::new()),
        "account=unpaid" => (StatusCode::PAYMENT_REQUIRED, String::new()),
        "account=broken" => (StatusCode::BAD_GATEWAY, String::new()),
        "account=float" => (StatusCode::OK, V2_BODY.replace("\"100.23\"", "100.23")),
        "account=precise" => (StatusCode::OK, V2_BODY.replace("100.23", "1e2")),
        _ => (StatusCode::OK, format!("{V2_BODY}{}", " ".repeat(4096))),
    };
    let (address, _) = accounts_server(by_account).await;
    let limits = Limits {
        max_body_bytes: 2048,
        ..Limits::default()
    };
    let client = client(limits);
    let access = access(address);
    let fetch = |id: &'static str| {
        let query = AccountsQuery::recent().with_accounts([id]).unwrap();
        let (client, access) = (&client, &access);
        async move { client.accounts(access, &query).await.unwrap_err() }
    };

    assert!(matches!(
        fetch("revoked").await,
        SimplefinError::AccessRefused
    ));
    assert!(matches!(
        fetch("unpaid").await,
        SimplefinError::PaymentRequired
    ));
    assert!(matches!(fetch("broken").await, SimplefinError::Status(502)));
    // A JSON number and a malformed string are both refused.
    for id in ["float", "precise"] {
        let error = fetch(id).await;
        assert!(matches!(error, SimplefinError::Decode { .. }), "{error:?}");
    }
    assert!(matches!(
        fetch("large").await,
        SimplefinError::TooLarge(2048)
    ));

    // Wrong credentials reach the server as a 403.
    let wrong = AccessUrl::parse(&format!("http://{USER}:nope@{address}/simplefin")).unwrap();
    let answer = client.accounts(&wrong, &AccountsQuery::recent()).await;
    assert!(
        matches!(answer, Err(SimplefinError::AccessRefused)),
        "{answer:?}"
    );
}

#[test]
fn amounts_are_read_exactly_or_refused() {
    let minor = |text: &str, digits| text.parse::<Decimal>().and_then(|d| d.minor_units(digits));
    assert_eq!(minor("12.34", 2), Ok(1234));
    assert_eq!(minor("-12.34", 2), Ok(-1234));
    assert_eq!(minor("-0.05", 2), Ok(-5));
    assert_eq!(minor("7", 2), Ok(700));
    assert_eq!(minor("-33293", 2), Ok(-3_329_300));
    assert_eq!(minor("0.1", 2), Ok(10));
    assert_eq!(minor("-0.00", 2), Ok(0));
    assert_eq!(minor("0012.30", 2), Ok(1230));
    assert_eq!(minor("1.005", 3), Ok(1005));
    assert_eq!(minor("250", 0), Ok(250));
    assert_eq!(minor("92233720368547758.07", 2), Ok(i64::MAX));
    assert_eq!(minor("-92233720368547758.08", 2), Ok(i64::MIN));

    // A third decimal place is refused, never rounded, even when it is a zero.
    assert_eq!(minor("12.345", 2), Err(AmountError::TooPrecise));
    assert_eq!(minor("12.340", 2), Err(AmountError::TooPrecise));
    assert_eq!(minor("0.5", 0), Err(AmountError::TooPrecise));
    assert_eq!(minor("92233720368547758.08", 2), Err(AmountError::Overflow));
    assert_eq!(minor("92233720368547759", 2), Err(AmountError::Overflow));
    for malformed in [
        "",
        "-",
        ".",
        "1.",
        ".5",
        "+1.00",
        "1,000.00",
        "1 000",
        " 1.00",
        "1.00 ",
        "1e2",
        "--1",
        "1.2.3",
        "0x10",
        "NaN",
        "١٢",
        "1.0000000000",
    ] {
        assert_eq!(
            minor(malformed, 2),
            Err(AmountError::Malformed),
            "{malformed:?}"
        );
    }
}

#[tokio::test]
async fn only_https_is_accepted_for_claim_and_access() {
    let plain_token = token("http://bridge.example.test/claim/abc");
    assert_eq!(SetupToken::parse(&plain_token), Err(InputError::NotHttps));
    assert_eq!(
        SetupToken::parse(&token("ftp://bridge.example.test/claim/abc")),
        Err(InputError::NotHttps)
    );
    assert_eq!(
        AccessUrl::parse("http://user:pass@bridge.example.test/simplefin"),
        Err(InputError::NotHttps)
    );
    assert!(SetupToken::parse(&token("https://bridge.example.test/claim/abc")).is_ok());
    assert!(AccessUrl::parse("https://user:pass@bridge.example.test/simplefin").is_ok());

    assert_eq!(
        SetupToken::parse("not base64!"),
        Err(InputError::TokenNotBase64)
    );
    assert_eq!(
        SetupToken::parse(&token("no url")),
        Err(InputError::TokenNotAUrl)
    );
    assert_eq!(
        SetupToken::parse(&token("https://u:p@bridge.example.test/claim/abc")),
        Err(InputError::UnexpectedCredentials)
    );
    for (url, error) in [
        (
            "https://bridge.example.test/simplefin",
            InputError::MissingCredentials,
        ),
        (
            "https://user@bridge.example.test/simplefin",
            InputError::MissingCredentials,
        ),
        (
            "https://user:pass@bridge.example.test/x?a=1",
            InputError::QueryOrFragment,
        ),
        (
            "https://user:%FF@bridge.example.test/x",
            InputError::CredentialEncoding,
        ),
        ("bridge.example.test", InputError::NotAUrl),
    ] {
        assert_eq!(AccessUrl::parse(url), Err(error), "{url}");
    }

    // A server that answers a claim with a plain-HTTP access URL is not believed.
    let app = Router::new().route(
        "/claim/{token}",
        post(|| async { "http://user:pass@bridge.example.test/simplefin" }),
    );
    let address = serve(app).await;
    let setup = SetupToken::parse(&token(&format!("http://{address}/claim/abc"))).unwrap();
    let answer = client(Limits::default()).claim(&setup).await;
    assert!(
        matches!(
            answer,
            Err(SimplefinError::BadAccessUrl(InputError::NotHttps))
        ),
        "{answer:?}"
    );
}

#[tokio::test]
async fn credentials_never_print() {
    let secret = "https://robin:hunter2-very-secret@bridge.example.test/simplefin";
    let access = AccessUrl::parse(secret).unwrap();
    assert_eq!(format!("{access:?}"), "AccessUrl(redacted)");
    assert_eq!(access.expose_secret(), secret);

    let setup = SetupToken::parse(&token("https://bridge.example.test/claim/ONE-TIME")).unwrap();
    assert_eq!(format!("{setup:?}"), "SetupToken(redacted)");

    // A refused value is not repeated by its error.
    let refused = AccessUrl::parse("http://robin:hunter2-very-secret@bridge.example.test/x");
    assert!(!format!("{refused:?}").contains("hunter2"));

    // Nothing listens here, so the request fails in transport; the error names no URL.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let closed = AccessUrl::parse(&format!(
        "http://robin:hunter2-very-secret@{address}/simplefin"
    ))
    .unwrap();
    let error = client(Limits::default())
        .accounts(&closed, &AccountsQuery::recent())
        .await
        .unwrap_err();
    assert!(matches!(error, SimplefinError::Transport(_)), "{error:?}");
    let printed = format!("{error} {error:?}");
    assert!(
        !printed.contains("hunter2") && !printed.contains("robin"),
        "{printed}"
    );
    assert!(!printed.contains(&address.to_string()), "{printed}");
}

#[test]
fn a_transaction_maps_to_a_bank_transaction_as_upstream_maps_it() {
    let set: crate::AccountSet = serde_json::from_str(V1_BODY).unwrap();
    let mapped = map_account(&set.accounts[0], MappingOptions::default()).unwrap();

    let posted = &mapped[0];
    assert_eq!(posted.account_external_id, "ACT-1");
    assert_eq!(posted.imported_id, "T-1");
    // The posting day, not the day the card was used.
    assert_eq!(posted.date, NaiveDate::from_ymd_opt(2023, 11, 14).unwrap());
    assert_eq!(posted.amount_minor, -1234);
    assert_eq!(posted.payee, "Pelican Grocery");
    assert_eq!(posted.notes.as_deref(), Some("POS 4417 PELICAN GROCERY"));
    assert!(!posted.is_pending);

    // Pending: dated by `transacted_at`; with no payee field, the description stands in.
    let pending = &mapped[1];
    assert_eq!(pending.date, NaiveDate::from_ymd_opt(2023, 11, 15).unwrap());
    assert_eq!(pending.amount_minor, -500);
    assert_eq!(pending.payee, "LANTERN COFFEE");
    assert_eq!(pending.notes.as_deref(), Some("LANTERN COFFEE"));
    assert!(pending.is_pending);
}

#[test]
fn a_transaction_that_cannot_be_mapped_refuses_its_account() {
    let with = |transaction: &str| {
        let body = format!(
            r#"{{"id": "ACT-1", "name": "Checking", "currency": "USD", "balance": "0",
                "balance-date": 1700000000, "transactions": [{transaction}]}}"#
        );
        let account: crate::Account = serde_json::from_str(&body).unwrap();
        map_account(&account, MappingOptions::default())
    };
    let three_places =
        r#"{"id": "T-1", "posted": 1700000000, "amount": "1.005", "description": ""}"#;
    assert_eq!(
        with(three_places),
        Err(MappingError::Amount(AmountError::TooPrecise))
    );
    let undated = r#"{"id": "T-1", "posted": 0, "amount": "1.00", "description": ""}"#;
    assert_eq!(with(undated), Err(MappingError::NoDate));
    let unnamed = r#"{"id": " ", "posted": 1700000000, "amount": "1.00", "description": ""}"#;
    assert_eq!(with(unnamed), Err(MappingError::NoId));

    // Pending without `transacted_at` falls back to `posted`; no text at all is an empty payee.
    let bare =
        r#"{"id": "T-1", "posted": 1700000000, "pending": true, "amount": "1", "description": ""}"#;
    let mapped = with(bare).unwrap();
    assert_eq!(
        mapped[0].date,
        NaiveDate::from_ymd_opt(2023, 11, 14).unwrap()
    );
    assert_eq!((mapped[0].payee.as_str(), &mapped[0].notes), ("", &None));
    assert!(mapped[0].is_pending);
}

#[test]
fn inputs_are_validated() {
    assert_eq!(DateRange::new(10, 10), Err(InputError::DateRange));
    assert_eq!(DateRange::new(-1, 10), Err(InputError::DateRange));
    assert_eq!(
        AccountsQuery::recent().with_accounts([""]),
        Err(InputError::AccountId)
    );
    assert_eq!(
        AccountsQuery::recent().with_accounts(["a\nb"]),
        Err(InputError::AccountId)
    );
    assert_eq!(
        AccountsQuery::recent().with_accounts(vec!["a"; 51]),
        Err(InputError::TooManyAccounts(50))
    );
    let zero = Limits {
        max_range_days: 0,
        ..Limits::default()
    };
    assert!(matches!(
        Client::new(reqwest::Client::new(), zero),
        Err(InputError::Limit(_))
    ));
}

#[test]
fn request_count_is_the_number_of_windows_a_read_sends() {
    let limits = Limits {
        max_range_days: 30,
        max_windows: 3,
        ..Limits::default()
    };
    let client = client(limits);
    let count = |days: i64| {
        let range = DateRange::new(0, days * DAY).unwrap();
        client.request_count(&AccountsQuery::transactions(range))
    };
    assert_eq!(count(30), Ok(1));
    assert_eq!(count(61), Ok(3));
    assert!(matches!(count(91), Err(InputError::RangeTooLong { .. })));
    assert_eq!(client.request_count(&AccountsQuery::balances()), Ok(1));
    assert_eq!(client.request_count(&AccountsQuery::recent()), Ok(1));
}

#[test]
fn redirect_target_is_read_without_its_credential_or_query() {
    use reqwest::header::HeaderValue;
    use url::Url;

    use crate::redirect::target;

    let asked = Url::parse("https://bridge.example.test/simplefin/accounts?start-date=1").unwrap();
    let to = |location: &'static str| target(&asked, Some(&HeaderValue::from_static(location)));

    let elsewhere = to("https://robin:hunter2@other.example.test:8443/v2/accounts?key=s3cret#top");
    let elsewhere = elsewhere.unwrap();
    assert_eq!(
        (
            elsewhere.scheme.as_str(),
            elsewhere.host.as_str(),
            elsewhere.port,
            elsewhere.path.as_str(),
            elsewhere.is_same_origin
        ),
        (
            "https",
            "other.example.test",
            Some(8443),
            "/v2/accounts",
            false
        )
    );
    let said = format!("{elsewhere:?}");
    for secret in ["robin", "hunter2", "s3cret", "key="] {
        assert!(!said.contains(secret), "{said}");
    }

    // A relative Location is the same origin; another scheme or port is not.
    let slash = to("/simplefin/accounts/?start-date=1").unwrap();
    assert_eq!(
        (slash.path.as_str(), slash.is_same_origin),
        ("/simplefin/accounts/", true)
    );
    assert!(
        !to("http://bridge.example.test/simplefin/accounts")
            .unwrap()
            .is_same_origin
    );
    assert!(
        !to("https://bridge.example.test:444/x")
            .unwrap()
            .is_same_origin
    );
    assert!(
        to("https://bridge.example.test:443/x")
            .unwrap()
            .is_same_origin
    );
    assert_eq!(target(&asked, None), None);
    assert_eq!(to("http://"), None);
}

#[test]
fn request_log_line_holds_dates_and_flags_and_counts_account_ids() {
    let range = DateRange::new(1_700_000_000, 1_700_086_400).unwrap();
    let query = AccountsQuery::transactions(range)
        .with_pending(true)
        .with_accounts(["ACT-private-1", "ACT-private-2"])
        .unwrap();
    let said = crate::send::loggable(&query.pairs(Some(range)));
    assert_eq!(
        said,
        "start-date=1700000000 end-date=1700086400 pending=1 account x2"
    );
    assert!(!said.contains("ACT-private"));
}

/// A server that logs each request's path and whether it carried the credential, and answers
/// `/simplefin/accounts` with a 307 to `location`; any other path answers the accounts.
async fn redirecting_server(location: impl Fn(SocketAddr) -> String) -> (SocketAddr, Log) {
    use axum::http::Uri;
    use axum::http::header::LOCATION;

    let log = Log::default();
    let seen = log.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let to = location(address);
    let handler = move |uri: Uri, headers: HeaderMap| {
        let line = format!("{} authorized={}", uri.path(), is_authorized(&headers));
        seen.lock().unwrap().push(line);
        let answer = if uri.path() == "/simplefin/accounts" {
            (
                StatusCode::TEMPORARY_REDIRECT,
                [(LOCATION, to.clone())],
                String::new(),
            )
        } else {
            (
                StatusCode::OK,
                [(LOCATION, String::new())],
                V2_BODY.to_owned(),
            )
        };
        async move { answer }
    };
    let app = Router::new().fallback(handler);
    tokio::spawn(async move { axum::serve(listener, app).await });
    (address, log)
}

fn unfollowing_client() -> Client {
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    Client::new(http, Limits::default()).unwrap()
}

#[tokio::test]
async fn redirect_to_the_same_origin_is_followed_with_the_credential() {
    let (address, log) = redirecting_server(|_| "/simplefin/v2/accounts?moved=1".to_owned()).await;
    let set = unfollowing_client()
        .accounts(&access(address), &AccountsQuery::recent())
        .await
        .unwrap();
    assert_eq!(set.accounts.len(), 1);
    assert_eq!(
        *log.lock().unwrap(),
        [
            "/simplefin/accounts authorized=true",
            "/simplefin/v2/accounts authorized=true"
        ]
    );
}

#[tokio::test]
async fn redirect_to_another_origin_is_refused_and_nothing_is_sent_there() {
    let (other, other_log) = redirecting_server(|_| String::new()).await;
    let (address, log) = redirecting_server(move |_| {
        format!("http://robin:hunter2@{other}/simplefin/elsewhere?key=s3cret")
    })
    .await;
    let answer = unfollowing_client()
        .accounts(&access(address), &AccountsQuery::recent())
        .await;
    let Err(SimplefinError::RedirectElsewhere(host)) = &answer else {
        panic!("not refused as a redirect elsewhere: {answer:?}");
    };
    assert_eq!(host, "127.0.0.1");
    let said = answer.unwrap_err().to_string();
    assert_eq!(
        said,
        "The bank bridge sent us to another address (127.0.0.1). Nothing was sent there."
    );
    assert_eq!(log.lock().unwrap().len(), 1);
    assert!(
        other_log.lock().unwrap().is_empty(),
        "the other host was asked"
    );
}

#[tokio::test]
async fn redirect_loop_ends_after_three_hops() {
    let (address, log) = redirecting_server(|_| "/simplefin/accounts".to_owned()).await;
    let answer = unfollowing_client()
        .accounts(&access(address), &AccountsQuery::recent())
        .await;
    assert!(
        matches!(answer, Err(SimplefinError::TooManyRedirects)),
        "{answer:?}"
    );
    assert_eq!(log.lock().unwrap().len(), 4);

    // With no redirect allowed the first one ends the request.
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let limits = Limits {
        max_redirects: 0,
        ..Limits::default()
    };
    let none = Client::new(http, limits).unwrap();
    let answer = none
        .accounts(&access(address), &AccountsQuery::recent())
        .await;
    assert!(
        matches!(answer, Err(SimplefinError::TooManyRedirects)),
        "{answer:?}"
    );
    assert_eq!(log.lock().unwrap().len(), 5);
}

#[test]
fn redirect_rule_allows_the_same_origin_and_https_siblings_only() {
    use reqwest::{Method, StatusCode};
    use url::Url;

    use crate::redirect::{is_allowed, is_followable};

    let first = Url::parse("https://beta-bridge.example.test/simplefin").unwrap();
    let allowed = |to: &str| is_allowed(&first, &Url::parse(to).unwrap(), true);
    assert!(allowed("https://beta-bridge.example.test/other"));
    assert!(allowed("https://bridge.example.test/simplefin/accounts"));
    assert!(!allowed("http://bridge.example.test/simplefin/accounts"));
    assert!(!allowed(
        "https://bridge.example.test:8443/simplefin/accounts"
    ));
    assert!(!allowed(
        "https://bridge.example.invalid/simplefin/accounts"
    ));
    assert!(!allowed("https://example.test/simplefin/accounts"));
    assert!(!allowed("https://beta-bridge.example.test.evil.invalid/x"));
    assert!(!allowed("https://192.0.2.7/x"));
    // A host directly under a top-level name has no parent to share.
    let short = Url::parse("https://bridge.test/simplefin").unwrap();
    assert!(!is_allowed(
        &short,
        &Url::parse("https://other.test/x").unwrap(),
        true
    ));
    // Nor does a trailing dot make one, and it never matches a name without it.
    let dotted = Url::parse("https://bridge.test./simplefin").unwrap();
    assert!(!is_allowed(
        &dotted,
        &Url::parse("https://other.test./x").unwrap(),
        true
    ));
    // The same name written with its root dot is the same sibling.
    assert!(allowed("https://bridge.example.test./x"));
    // Whole labels, not a suffix of text; case is not a way around.
    assert!(!allowed("https://bridge.evilexample.test/x"));
    assert!(!allowed("https://evilexample.test/x"));
    assert!(allowed("https://BRIDGE.Example.TEST/x"));
    // An address is never a sibling, in either place.
    let address = Url::parse("https://192.0.2.7/simplefin").unwrap();
    assert!(!is_allowed(
        &address,
        &Url::parse("https://192.0.2.8/x").unwrap(),
        true
    ));
    assert!(!allowed("https://[2001:db8::1]/x"));
    // Switched off, only the origin first asked is left.
    let sibling = Url::parse("https://bridge.example.test/x").unwrap();
    assert!(!is_allowed(&first, &sibling, false));
    assert!(is_allowed(
        &first,
        &Url::parse("https://beta-bridge.example.test/y").unwrap(),
        false
    ));

    assert!(is_followable(StatusCode::TEMPORARY_REDIRECT, &Method::POST));
    assert!(is_followable(StatusCode::PERMANENT_REDIRECT, &Method::GET));
    assert!(is_followable(StatusCode::FOUND, &Method::GET));
    assert!(!is_followable(StatusCode::FOUND, &Method::POST));
    assert!(!is_followable(StatusCode::NOT_MODIFIED, &Method::GET));
}

#[test]
fn an_amount_prints_as_it_was_read() {
    for text in ["12.34", "-12.34", "-0.05", "7", "0.10", "1.005", "-250"] {
        assert_eq!(text.parse::<Decimal>().unwrap().to_string(), text);
    }
}
