//! The cookie's name and attributes for each kind of public URL, what is read back from a
//! request, and which requests pass for the web UI's own. Hosts are invented.
use axum::http::header::{COOKIE, HOST, ORIGIN};
use axum::http::{HeaderMap, HeaderValue, Method};
use chrono::{Duration, TimeZone, Utc};
use fgbudget_auth::PublicUrl;

use super::cookie::MAX_AGE_SECONDS;
use super::{Carried, REQUEST_HEADER, SessionCookie};

const HTTPS: &str = "https://budget.example.test";
const HTTP: &str = "http://budget.example.test:8080";

fn cookie(public_url: Option<&str>) -> SessionCookie {
    let public_url = public_url.map(|url| PublicUrl::parse(url).unwrap());
    SessionCookie::new(public_url.as_ref())
}

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        headers.append(*name, HeaderValue::from_str(value).unwrap());
    }
    headers
}

#[test]
fn session_cookie_takes_the_host_prefix_and_secure_only_over_https() {
    let now = Utc.with_ymd_and_hms(2026, 11, 17, 12, 0, 0).unwrap();
    let hour = Some(now + Duration::seconds(3600));
    let secure = cookie(Some(HTTPS));
    assert_eq!(secure.name(), "__Host-fgbudget_session");
    assert_eq!(
        secure.set("abc123", hour, now).unwrap(),
        "__Host-fgbudget_session=abc123; Max-Age=3600; Path=/; HttpOnly; SameSite=Strict; Secure"
    );
    assert_eq!(
        secure.clear(),
        "__Host-fgbudget_session=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict; Secure"
    );
    for plain in [cookie(Some(HTTP)), cookie(None)] {
        assert_eq!(plain.name(), "fgbudget_session");
        assert_eq!(
            plain.set("abc123", hour, now).unwrap(),
            "fgbudget_session=abc123; Max-Age=3600; Path=/; HttpOnly; SameSite=Strict"
        );
        assert_eq!(
            plain.clear(),
            "fgbudget_session=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict"
        );
    }
}

#[test]
fn session_cookie_lives_as_long_as_its_session_and_400_days_at_most() {
    let now = Utc.with_ymd_and_hms(2026, 11, 17, 12, 0, 0).unwrap();
    let ends_in = |seconds: i64| Some(now + Duration::seconds(seconds));
    assert_eq!(SessionCookie::max_age(None, now), MAX_AGE_SECONDS);
    assert_eq!(MAX_AGE_SECONDS, 34_560_000);
    assert_eq!(SessionCookie::max_age(ends_in(90), now), 90);
    assert_eq!(
        SessionCookie::max_age(ends_in(MAX_AGE_SECONDS + 1), now),
        MAX_AGE_SECONDS
    );
    // Never 0, which would delete the cookie of a session with a moment left.
    assert_eq!(SessionCookie::max_age(ends_in(0), now), 1);
    assert_eq!(SessionCookie::max_age(ends_in(-5), now), 1);
}

#[test]
fn session_cookie_carries_nothing_that_is_not_shaped_like_a_token() {
    let now = Utc.with_ymd_and_hms(2026, 11, 17, 12, 0, 0).unwrap();
    let plain = cookie(None);
    let long = "a".repeat(513);
    for refused in [
        "",
        "a b",
        "a;b",
        "a; Domain=evil.example.test",
        "a=b",
        "a\"b",
        "caf\u{e9}",
        long.as_str(),
    ] {
        assert!(plain.set(refused, None, now).is_none(), "{refused}");
    }
    assert!(plain.set(&"a".repeat(512), None, now).is_some());
    assert!(plain.set("fgb_0a1b.c-d~e", None, now).is_some());
}

#[test]
fn session_cookie_is_read_by_its_own_name_and_only_when_sent_once() {
    let (plain, secure) = (cookie(None), cookie(Some(HTTPS)));
    let one = headers(&[("cookie", "theme=dark; fgbudget_session=abc123; other=a=b")]);
    assert_eq!(plain.read(&one), Carried::Token("abc123"));
    // Over https only the prefixed name is the session; the plain one is anybody's.
    assert_eq!(secure.read(&one), Carried::Nothing);
    let prefixed = headers(&[("cookie", "__Host-fgbudget_session=abc123")]);
    assert_eq!(secure.read(&prefixed), Carried::Token("abc123"));
    assert_eq!(plain.read(&prefixed), Carried::Nothing);

    assert_eq!(plain.read(&HeaderMap::new()), Carried::Nothing);
    let other = headers(&[("cookie", "xfgbudget_session=abc; fgbudget_sessionx=abc")]);
    assert_eq!(plain.read(&other), Carried::Nothing);

    let twice = headers(&[("cookie", "fgbudget_session=abc; fgbudget_session=abc")]);
    assert_eq!(plain.read(&twice), Carried::Unusable);
    let split = headers(&[
        ("cookie", "fgbudget_session=abc"),
        ("cookie", "fgbudget_session=def"),
    ]);
    assert_eq!(plain.read(&split), Carried::Unusable);
    for value in ["", "a b", "\"abc\"", "a,b"] {
        let sent = format!("fgbudget_session={value}");
        let odd = headers(&[("cookie", sent.as_str())]);
        assert_eq!(plain.read(&odd), Carried::Unusable, "{value}");
    }
    // Another cookie's bytes do not hide the session beside it.
    let mut raw = HeaderMap::new();
    let bytes = b"note=caf\xe9; fgbudget_session=abc123";
    raw.insert(COOKIE, HeaderValue::from_bytes(bytes).unwrap());
    assert_eq!(plain.read(&raw), Carried::Token("abc123"));
}

#[test]
fn own_request_needs_the_marker_header_exactly_once() {
    let known = cookie(Some(HTTPS));
    assert!(known.is_own_request(&headers(&[(REQUEST_HEADER, "1")])));
    assert!(!known.is_own_request(&HeaderMap::new()));
    for value in ["", "0", "true", "11", " 1x"] {
        assert!(
            !known.is_own_request(&headers(&[(REQUEST_HEADER, value)])),
            "{value}"
        );
    }
    let twice = headers(&[(REQUEST_HEADER, "1"), (REQUEST_HEADER, "1")]);
    assert!(!known.is_own_request(&twice));
}

#[test]
fn own_request_compares_origin_with_the_public_url_when_there_is_one() {
    let known = cookie(Some(HTTPS));
    let from = |origin: &str| headers(&[(REQUEST_HEADER, "1"), ("origin", origin)]);
    assert!(known.is_own_request(&from(HTTPS)));
    for other in [
        "http://budget.example.test",
        "https://budget.example.test:8443",
        "https://evil.example.test",
        "https://budget.example.test.evil.example.test",
        "https://budget.example.test/",
        "null",
        "",
    ] {
        assert!(!known.is_own_request(&from(other)), "{other}");
    }
    // The request's own Host is not asked when the server knows where it lives.
    let mut spoofed = from("https://evil.example.test");
    spoofed.insert(HOST, HeaderValue::from_static("evil.example.test"));
    assert!(!known.is_own_request(&spoofed));
    let mut twice = from(HTTPS);
    twice.append(ORIGIN, HeaderValue::from_static(HTTPS));
    assert!(!known.is_own_request(&twice));
}

#[test]
fn own_request_compares_origin_with_host_when_no_public_url_is_set() {
    let unknown = cookie(None);
    let from = |host: &str, origin: &str| {
        headers(&[(REQUEST_HEADER, "1"), ("host", host), ("origin", origin)])
    };
    assert!(unknown.is_own_request(&from("127.0.0.1:5006", "http://127.0.0.1:5006")));
    // A front may have spoken TLS for the server, which then cannot know the scheme.
    assert!(unknown.is_own_request(&from("budget.example.test", "https://budget.example.test")));
    assert!(unknown.is_own_request(&from("Budget.Example.Test", "https://budget.example.test")));
    for (host, origin) in [
        ("127.0.0.1:5006", "http://127.0.0.1:5007"),
        ("127.0.0.1:5006", "http://evil.example.test"),
        ("127.0.0.1:5006", "null"),
        ("127.0.0.1:5006", "ftp://127.0.0.1:5006"),
        ("127.0.0.1:5006", "127.0.0.1:5006"),
        ("", "http://"),
    ] {
        assert!(
            !unknown.is_own_request(&from(host, origin)),
            "{host} {origin}"
        );
    }
    let no_host = headers(&[(REQUEST_HEADER, "1"), ("origin", "http://127.0.0.1:5006")]);
    assert!(!unknown.is_own_request(&no_host));
    // No Origin at all: the marker header alone is what a cross-site page cannot send.
    assert!(unknown.is_own_request(&headers(&[(REQUEST_HEADER, "1")])));
}

#[test]
fn own_request_refuses_any_fetch_site_but_same_origin() {
    let known = cookie(Some(HTTPS));
    let from = |site: &str| {
        headers(&[
            (REQUEST_HEADER, "1"),
            ("origin", HTTPS),
            ("sec-fetch-site", site),
        ])
    };
    assert!(known.is_own_request(&from("same-origin")));
    for site in ["cross-site", "same-site", "none", "", "Same-Origin"] {
        assert!(!known.is_own_request(&from(site)), "{site}");
    }
}

#[test]
fn own_request_is_asked_only_of_methods_that_change_something() {
    let known = cookie(Some(HTTPS));
    let bare = HeaderMap::new();
    for method in [Method::GET, Method::HEAD, Method::OPTIONS] {
        assert!(known.is_admitted(&method, &bare), "{method}");
    }
    let marked = headers(&[(REQUEST_HEADER, "1"), ("origin", HTTPS)]);
    for method in [Method::POST, Method::PUT, Method::PATCH, Method::DELETE] {
        assert!(!known.is_admitted(&method, &bare), "{method}");
        assert!(known.is_admitted(&method, &marked), "{method}");
    }
}
