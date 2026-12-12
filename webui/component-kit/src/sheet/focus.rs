//! Where the keyboard is while a sheet is open: inside it, and back on its opener after.

/// What Tab stops on inside the open sheet.
#[cfg(target_arch = "wasm32")]
const STOPS: &str = ".sheet button:not([disabled]), .sheet input:not([disabled]), \
     .sheet select:not([disabled]), .sheet textarea:not([disabled]), .sheet a[href], \
     .sheet [tabindex='0']";

/// The control that had the keyboard when the sheet opened.
#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
pub(crate) struct Opener(Option<web_sys::HtmlElement>);

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub(crate) struct Opener;

#[cfg(target_arch = "wasm32")]
impl Opener {
    pub(crate) fn current() -> Self {
        use wasm_bindgen::JsCast;
        let active = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.active_element())
            .and_then(|element| element.dyn_into().ok());
        Self(active)
    }

    /// Hands the keyboard back. An opener that has left the page takes nothing.
    pub(crate) fn restore(&self) {
        if let Some(element) = &self.0 {
            let _ = element.focus();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Opener {
    pub(crate) fn current() -> Self {
        Self
    }

    pub(crate) fn restore(&self) {}
}

/// Keeps Tab inside the sheet: past its last stop comes its first, and the other way round.
/// True when it moved the focus itself, so the browser must not move it again.
#[cfg(target_arch = "wasm32")]
pub(crate) fn wrap_tab(is_backward: bool) -> bool {
    use wasm_bindgen::JsCast;
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return false;
    };
    let Ok(stops) = document.query_selector_all(STOPS) else {
        return false;
    };
    let Some(last_index) = stops.length().checked_sub(1) else {
        return false;
    };
    let (first, last) = (stops.item(0), stops.item(last_index));
    let (edge, target) = if is_backward {
        (first, last)
    } else {
        (last, first)
    };
    let active = document.active_element();
    let is_inside = active
        .as_ref()
        .is_some_and(|active| active.closest(".sheet").ok().flatten().is_some());
    let is_at_edge = match (&active, &edge) {
        (Some(active), Some(edge)) => active.is_same_node(Some(edge)),
        _ => false,
    };
    // The sheet itself holds the focus right after opening; backward from there is its end.
    let is_on_sheet = active
        .as_ref()
        .is_some_and(|active| active.class_list().contains("sheet"));
    if !is_at_edge && is_inside && !(is_backward && is_on_sheet) {
        return false;
    }
    match target.and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok()) {
        Some(element) => element.focus().is_ok(),
        None => false,
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn wrap_tab(_is_backward: bool) -> bool {
    false
}
