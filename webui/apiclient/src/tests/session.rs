//! The session cookie as the client sees it: a token it was handed is traded once and never
//! named again, and the page a sign-in comes back to is only ever a path of this origin.
use fgbudget_webui_model::{AccountApi, BackendError, SessionApi};

use super::{Canned, SESSION, now};
use crate::{HttpBackend, return_path};

const TRADE: &str = "POST /api/v1/session/cookie [tok] -";
const ASK: &str = "GET /api/v1/session [-] -";

#[test]
fn a_handed_over_token_is_traded_once_for_the_cookie_and_never_named_again() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_handover("tok");
    // The trade answers 204 with no body: the token is not repeated to the page.
    wire.reply(204, "").data(SESSION).data(SESSION).data("[]");
    assert!(now(backend.session()).is_ok());
    assert!(now(backend.session()).is_ok());
    assert!(now(backend.accounts()).unwrap().is_empty());
    assert_eq!(
        wire.sent(),
        [
            TRADE,
            ASK,
            ASK,
            "GET /api/v1/accounts?budget=budget-home [-] -"
        ]
    );
}

#[test]
fn a_handover_the_server_refuses_is_dropped_and_the_cookie_still_answers() {
    // Another tab's cookie is still good: a spent token in this one does not sign it out.
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_handover("tok");
    wire.refusal(401, "unauthenticated", "The session has expired")
        .data(SESSION);
    assert!(now(backend.session()).is_ok());
    // No cookie either: signed out, and the token is not tried again.
    let none = Canned::default();
    let backend = HttpBackend::new(&none).with_handover("tok");
    for _ in 0..3 {
        none.refusal(401, "unauthenticated", "Sign in");
    }
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    assert_eq!(wire.sent(), [TRADE, ASK]);
    assert_eq!(none.sent(), [TRADE, ASK, ASK]);
}

#[test]
fn a_handover_the_server_never_judged_is_kept_for_the_next_try() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_handover("tok");
    // Nothing answers, then a server that is starting, then the server.
    let offline = now(backend.session());
    assert!(matches!(offline, Err(BackendError::Unavailable(_))));
    wire.refusal(503, "unavailable", "Starting");
    let starting = now(backend.session());
    assert!(matches!(starting, Err(BackendError::Unavailable(_))));
    wire.reply(204, "").data(SESSION);
    assert!(now(backend.session()).is_ok());
    assert_eq!(wire.sent(), [TRADE, TRADE, TRADE, ASK]);
}

#[test]
fn a_handover_from_a_page_the_server_does_not_own_says_so_and_is_dropped() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_handover("tok");
    wire.refusal(403, "unauthorized", "Not the fgbudget web page");
    let refused = now(backend.session());
    let Err(BackendError::Unavailable(why)) = refused else {
        panic!("a refused trade is not a session");
    };
    assert!(why.contains("public URL"), "{why}");
    wire.refusal(401, "unauthenticated", "Sign in");
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    assert_eq!(wire.sent(), [TRADE, ASK]);
}

#[test]
fn signing_out_drops_a_handover_that_was_never_traded() {
    let wire = Canned::default();
    let backend = HttpBackend::new(&wire).with_handover("tok");
    wire.data("null").refusal(401, "unauthenticated", "Sign in");
    now(backend.sign_out()).unwrap();
    assert_eq!(now(backend.session()), Err(BackendError::Unauthenticated));
    assert_eq!(wire.sent(), ["POST /api/v1/sign-out [-] -", ASK]);
}

#[test]
fn return_path_is_a_path_of_this_origin_or_nothing() {
    for kept in [
        "/",
        "/categories/3f6c2d",
        "/transactions?account=acct-1&q=caf%C3%A9",
        "/accounts/a%20b",
        "/openid-cb-notes",
    ] {
        assert_eq!(return_path(kept), Some(kept), "{kept}");
    }
    let long = format!("/{}", "a".repeat(2048));
    for refused in [
        "",
        "categories/3",
        "//evil.example",
        "//evil.example/categories/3",
        "https://evil.example/",
        "http://evil.example",
        "javascript:alert(1)",
        "/\\evil.example",
        "/\\/evil.example",
        "\\\\evil.example",
        "/categories\\3",
        "/a\tb",
        "/\n/evil.example",
        "/a\u{0}",
        " /categories/3",
        "/categories/3#token=abc",
        "/openid-cb",
        "/openid-cb?token=abc",
        long.as_str(),
    ] {
        assert_eq!(return_path(refused), None, "{refused:?}");
    }
}
