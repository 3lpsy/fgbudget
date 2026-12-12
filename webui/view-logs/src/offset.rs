/// How far the viewer's wall time is ahead of UTC at `at_ms`, in seconds, from the browser.
/// A moment across a daylight-saving change from now has another offset than now.
#[cfg(target_arch = "wasm32")]
pub(crate) fn offset_at(at_ms: i64) -> i64 {
    // Minutes as a float, far inside what an i64 holds.
    let at = js_sys::Date::new(&(at_ms as f64).into());
    -(at.get_timezone_offset() as i64) * 60
}

/// The host build runs tests only; they pass the zone they mean.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn offset_at(_at_ms: i64) -> i64 {
    0
}
