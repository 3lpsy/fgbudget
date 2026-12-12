use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind};

/// A destructive way out of a sheet: one quiet line under the footer, apart from the action
/// the sheet is for. It only leads to the question that confirms.
#[component]
pub(crate) fn Apart(#[props(into)] label: String, onclick: EventHandler<()>) -> Element {
    rsx! {
        div { class: "apart",
            Button { kind: ButtonKind::Remove, onclick: move |_| onclick.call(()), "{label}" }
        }
    }
}
