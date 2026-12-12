//! The options a person picked last, kept in the browser under the picker's `recent` name.

/// The most values remembered per name.
const KEPT: usize = 8;

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

#[cfg(target_arch = "wasm32")]
fn key(name: &str) -> String {
    format!("fgbudget.recent.{name}")
}

/// The values picked under `name`, newest first. Nothing for an empty name.
#[cfg(target_arch = "wasm32")]
pub(super) fn recent(name: &str) -> Vec<String> {
    if name.is_empty() {
        return Vec::new();
    }
    let stored = storage().and_then(|storage| storage.get_item(&key(name)).ok().flatten());
    stored
        .map(|text| text.lines().map(str::to_owned).collect())
        .unwrap_or_default()
}

/// Puts `value` first among the values picked under `name`.
#[cfg(target_arch = "wasm32")]
pub(super) fn remember(name: &str, value: &str) {
    // A value with a line break would read back as two.
    if name.is_empty() || value.is_empty() || value.contains('\n') {
        return;
    }
    let mut values = recent(name);
    values.retain(|held| held != value);
    values.insert(0, value.to_owned());
    values.truncate(KEPT);
    if let Some(storage) = storage() {
        let _ = storage.set_item(&key(name), &values.join("\n"));
    }
}

/// Brings the highlighted option into view, so the arrow keys never leave what is shown.
#[cfg(target_arch = "wasm32")]
pub(super) fn show(element_id: &str) {
    let document = web_sys::window().and_then(|window| window.document());
    if let Some(element) = document.and_then(|document| document.get_element_by_id(element_id)) {
        let options = web_sys::ScrollIntoViewOptions::new();
        options.set_block(web_sys::ScrollLogicalPosition::Nearest);
        element.scroll_into_view_with_scroll_into_view_options(&options);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn recent(_name: &str) -> Vec<String> {
    let _ = KEPT;
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn remember(_name: &str, _value: &str) {}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn show(_element_id: &str) {}
