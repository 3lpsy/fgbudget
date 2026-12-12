//! What the browser keeps between page loads: the chosen budget in `localStorage`, and in
//! `sessionStorage` the page a sign-in should come back to and when this tab began it. No credential rests here: the
//! session is a cookie script cannot read. Every access may fail (storage can be blocked or
//! full); the app then simply does not remember.

#[cfg(target_arch = "wasm32")]
mod browser {
    use web_sys::Storage;

    fn session() -> Option<Storage> {
        web_sys::window()?.session_storage().ok().flatten()
    }

    fn local() -> Option<Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn area(is_session: bool) -> Option<Storage> {
        if is_session { session() } else { local() }
    }

    pub(crate) fn load(is_session: bool, key: &str) -> Option<String> {
        area(is_session)?.get_item(key).ok().flatten()
    }

    pub(crate) fn save(is_session: bool, key: &str, value: Option<&str>) {
        if let Some(area) = area(is_session) {
            let _ = match value {
                Some(value) => area.set_item(key, value),
                None => area.remove_item(key),
            };
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod browser {
    pub(crate) fn load(_is_session: bool, _key: &str) -> Option<String> {
        None
    }

    pub(crate) fn save(_is_session: bool, _key: &str, _value: Option<&str>) {}
}

/// Where earlier versions of the page kept the session token.
const LEGACY_TOKEN: &str = "fgbudget.token";
const RETURN_PATH: &str = "fgbudget.after-sign-in";
const SIGN_IN_START: &str = "fgbudget.sign-in-start";
const BUDGET: &str = "fgbudget.budget";

/// The token an earlier version of the page left in this tab, removed as it is read.
pub(crate) fn take_legacy_token() -> Option<String> {
    let token = browser::load(true, LEGACY_TOKEN);
    browser::save(true, LEGACY_TOKEN, None);
    token
}

// Only a browser has a page to come back to; the host build reads and writes neither.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn set_return_path(path: Option<&str>) {
    browser::save(true, RETURN_PATH, path);
}

/// The page a sign-in left from, removed as it is read: it is good for one return.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn take_return_path() -> Option<String> {
    let path = browser::load(true, RETURN_PATH);
    browser::save(true, RETURN_PATH, None);
    path
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn set_sign_in_start(millis: &str) {
    browser::save(true, SIGN_IN_START, Some(millis));
}

/// When this tab left for the provider, removed as it is read: one callback per sign-in.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(crate) fn take_sign_in_start() -> Option<String> {
    let started = browser::load(true, SIGN_IN_START);
    browser::save(true, SIGN_IN_START, None);
    started
}

pub(crate) fn budget() -> Option<String> {
    browser::load(false, BUDGET)
}

pub(crate) fn set_budget(id: Option<&str>) {
    browser::save(false, BUDGET, id);
}
