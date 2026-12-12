use dioxus::prelude::*;
use fgbudget_webui_component_kit::Chip;

use super::state::Selection;

/// The toolbar's way into selecting several rows, and out of it again.
#[component]
pub fn SelectToggle(selection: Selection) -> Element {
    let is_picking = selection.is_picking();
    rsx! {
        Chip { is_on: is_picking, onclick: move |_| selection.set_picking(!is_picking), "Select" }
    }
}
