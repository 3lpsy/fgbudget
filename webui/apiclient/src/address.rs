//! A token handed over in the address bar: the sign-in callback's, or a development key. And
//! the page a sign-in comes back to, which is only ever a path on this origin.

/// The UI route the server's OpenID callback returns the browser to, with `?token=`.
pub const CALLBACK_PATH: &str = "/openid-cb";

const QUERY: &str = "?token=";
const FRAGMENT: &str = "#token=";
/// A session token or an API key: longer than this is not one.
const MAX_TOKEN_BYTES: usize = 512;
/// A path and query longer than this is nothing the app links to.
const MAX_RETURN_PATH_BYTES: usize = 2048;
/// How long after leaving for the provider this tab still takes a callback's token. The
/// server forgets the sign-in's state sooner.
const SIGN_IN_WINDOW_MS: f64 = 10.0 * 60.0 * 1000.0;

/// What the address carried when the page loaded.
#[derive(Clone, PartialEq, Eq)]
pub enum Handover {
    /// The session token of a sign-in that just finished.
    SignedIn(String),
    /// A key offered on any other page. Only a development server's UI takes it.
    Offered(String),
}

/// The text when it is shaped like a credential. Nothing else is ever sent as one.
pub(crate) fn token(text: &str) -> Option<String> {
    let is_token = !text.is_empty()
        && text.len() <= MAX_TOKEN_BYTES
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte));
    is_token.then(|| text.to_owned())
}

/// Reads a handover from an address. The callback path carries the session token as its whole
/// query, taken only when this tab `began` a sign-in: a link someone else sends must not sign
/// the browser into their account. Any other path may offer a key as its fragment.
pub fn handover(path: &str, query: &str, fragment: &str, began: bool) -> Option<Handover> {
    if path == CALLBACK_PATH {
        let token = token(query.strip_prefix(QUERY)?)?;
        return began.then_some(Handover::SignedIn(token));
    }
    token(fragment.strip_prefix(FRAGMENT)?).map(Handover::Offered)
}

/// Whether a sign-in this tab noted at `started` (wall time in milliseconds, as stored) is
/// recent enough at `now_ms` for its callback.
pub fn is_sign_in_pending(started: Option<&str>, now_ms: f64) -> bool {
    let started = started.and_then(|text| text.parse::<f64>().ok());
    started.is_some_and(|started| (0.0..=SIGN_IN_WINDOW_MS).contains(&(now_ms - started)))
}

/// Where a sign-in may come back to: a path of this origin with its query, as given, or
/// nothing. `//host`, a backslash (which a browser reads as a slash), a control character
/// (which a browser drops), a fragment and the callback itself are all refused, so a stored
/// value can never send the browser to another site or put a token back in the address.
pub fn return_path(target: &str) -> Option<&str> {
    let path = target.split('?').next().unwrap_or_default();
    let is_local = target.starts_with('/')
        && !target.starts_with("//")
        && target.len() <= MAX_RETURN_PATH_BYTES
        && !target
            .bytes()
            .any(|byte| byte == b'\\' || byte == b'#' || byte.is_ascii_control())
        && path != CALLBACK_PATH;
    is_local.then_some(target)
}

/// Takes the handover out of the address bar: read once, then gone from the URL and from the
/// history entry, before anything else runs. A finished sign-in lands on the page it was
/// asked from, so the router that reads the address next opens that page.
#[cfg(target_arch = "wasm32")]
pub(crate) fn take() -> Option<Handover> {
    use js_sys::wasm_bindgen::JsValue;

    let window = web_sys::window()?;
    let location = window.location();
    let path = location.pathname().ok()?;
    let (query, fragment) = (
        location.search().unwrap_or_default(),
        location.hash().unwrap_or_default(),
    );
    if path != CALLBACK_PATH && !fragment.starts_with(FRAGMENT) {
        return None;
    }
    let began = path == CALLBACK_PATH && {
        let started = crate::storage::take_sign_in_start();
        is_sign_in_pending(started.as_deref(), js_sys::Date::now())
    };
    let found = handover(&path, &query, &fragment, began);
    let stay = if path == CALLBACK_PATH {
        let wanted = crate::storage::take_return_path();
        let wanted = wanted.as_deref().and_then(return_path);
        wanted.unwrap_or("/").to_owned()
    } else {
        format!("{path}{query}")
    };
    if let Ok(history) = window.history() {
        // The token leaves the address whatever became of the page to come back to.
        if history
            .replace_state_with_url(&JsValue::NULL, "", Some(&stay))
            .is_err()
        {
            let _ = history.replace_state_with_url(&JsValue::NULL, "", Some("/"));
        }
    }
    found
}

/// The host build has no address bar.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn take() -> Option<Handover> {
    None
}

/// Notes the page the person is on and when this tab began the sign-in about to leave it.
#[cfg(target_arch = "wasm32")]
pub(crate) fn remember_return() {
    crate::storage::set_sign_in_start(&js_sys::Date::now().to_string());
    let Some(window) = web_sys::window() else {
        return;
    };
    let location = window.location();
    let here = format!(
        "{}{}",
        location.pathname().unwrap_or_default(),
        location.search().unwrap_or_default()
    );
    crate::storage::set_return_path(return_path(&here));
}

/// The host build has no page to come back to.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn remember_return() {}
