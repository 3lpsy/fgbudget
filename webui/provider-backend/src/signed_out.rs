//! A sign-out, told to the other tabs of this browser: they share the session cookie that
//! just ended and must not keep a budget on screen.

/// The `localStorage` key every tab watches. Its value says when, never who.
#[cfg(target_arch = "wasm32")]
const KEY: &str = "fgbudget.signed-out";

/// Tells the other tabs. Storage that is blocked or full tells nobody: their next call is
/// refused by the server and they sign out then.
#[cfg(target_arch = "wasm32")]
pub(crate) fn announce() {
    let storage = web_sys::window().and_then(|window| window.local_storage().ok().flatten());
    if let Some(storage) = storage {
        let _ = storage.set_item(KEY, &js_sys::Date::now().to_string());
    }
}

/// The host build has no other tab to tell.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn announce() {}

/// Resolves the next time another tab announces a sign-out. The browser raises `storage`
/// only in the tabs that did not write, so a tab never hears itself.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn elsewhere() {
    use js_sys::wasm_bindgen::JsCast;
    use web_sys::StorageEvent;

    let Some(window) = web_sys::window() else {
        return std::future::pending().await;
    };
    loop {
        let event = crate::events::next(&[(window.as_ref(), "storage")]).await;
        let Ok(event) = event.dyn_into::<StorageEvent>() else {
            continue;
        };
        // Any other key, and this one being removed, is not a sign-out.
        if event.key().as_deref() == Some(KEY) && event.new_value().is_some() {
            return;
        }
    }
}

/// The host build has no other tab to hear.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn elsewhere() {
    std::future::pending().await
}
