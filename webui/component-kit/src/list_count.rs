use dioxus::prelude::*;

use crate::ListEnd;

/// The line under a list that pages: how much it shows and, while it goes on, the list's end,
/// which asks for the next step each time one lands with the end still in sight.
#[component]
pub fn ListCount(
    #[props(into)] id: String,
    line: String,
    shown: usize,
    has_more: bool,
    /// Asks for the next step.
    onmore: EventHandler<()>,
    /// A step is on its way: the list stays, the button waits.
    #[props(default)]
    is_busy: bool,
) -> Element {
    rsx! {
        div { class: "count",
            span { id: "{id}", role: "status", "{line}" }
            if has_more {
                ListEnd { count: id.clone(), shown, is_busy, onmore }
            }
        }
    }
}
