/// Sends the browser to `url`: the sign-in provider's page. False when it cannot.
#[cfg(target_arch = "wasm32")]
pub(crate) fn go_to(url: &str) -> bool {
    web_sys::window().is_some_and(|window| window.location().assign(url).is_ok())
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn go_to(_url: &str) -> bool {
    false
}
