/// Resolves the next time the person comes back to the page: the window takes focus or its
/// tab is shown again. Another client may have written since, so what is loaded is stale.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn returned() {
    let Some(window) = web_sys::window() else {
        return std::future::pending().await;
    };
    let document = window.document();
    let mut targets = vec![(window.as_ref(), "focus")];
    if let Some(document) = document.as_ref() {
        targets.push((document.as_ref(), "visibilitychange"));
    }
    crate::events::next(&targets).await;
    // A tab shown again fires both events; the pause folds them into one reload.
    gloo_timers::future::TimeoutFuture::new(50).await;
}

/// The host build has no window to come back to.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn returned() {
    std::future::pending().await
}

/// True while the tab is in the background, where a reload would be for nobody.
#[cfg(target_arch = "wasm32")]
pub fn is_hidden() -> bool {
    let document = web_sys::window().and_then(|window| window.document());
    document.is_some_and(|document| document.hidden())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn is_hidden() -> bool {
    false
}
