use dioxus::prelude::*;

use crate::{Button, ButtonKind};

/// The end of a list that grows: in sight, it asks for the next step unless one is on its way
/// (`is_busy`), so one look adds one step; the button is for a keyboard. `count` is the id of
/// the list's count line, which stays after the last step: it takes the keyboard when the button
/// that held it goes, so the next Tab goes on from the list and not from the top of the page.
#[component]
pub fn ListEnd(
    shown: usize,
    onmore: EventHandler<()>,
    #[props(into)] count: String,
    #[props(default)] is_busy: bool,
) -> Element {
    let button = format!("{count}-more");
    let leaving = (button.clone(), count);
    // Runs while the button is still on the page, before the render that drops it lands.
    use_drop(move || hand_over(&leaving.0, &leaving.1));
    rsx! {
        Button { kind: ButtonKind::Quiet, id: button, is_busy, onclick: move |_| onmore.call(()),
            // Only the label is keyed by the rows shown: each step mounts a fresh watch, so an end
            // still in sight asks again, while the button and its keyboard focus stay.
            for mark in std::iter::once(shown) {
                span {
                    key: "{mark}",
                    onvisible: move |event: Event<VisibleData>| {
                        if event.data().is_intersecting().unwrap_or(false) && !is_busy {
                            onmore.call(());
                        }
                    },
                    "Show more"
                }
            }
        }
    }
}

/// Moves the keyboard from the button to the count line, when the button has it.
#[cfg(target_arch = "wasm32")]
fn hand_over(button: &str, count: &str) {
    use wasm_bindgen::JsCast;
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let is_held = document
        .active_element()
        .is_some_and(|active| active.id() == button);
    let line = document.get_element_by_id(count);
    let line = line.and_then(|line| line.dyn_into::<web_sys::HtmlElement>().ok());
    if let (true, Some(line)) = (is_held, line) {
        // Focusable from a script only, so Tab still passes it by.
        let _ = line.set_attribute("tabindex", "-1");
        let _ = line.focus();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn hand_over(_button: &str, _count: &str) {}
