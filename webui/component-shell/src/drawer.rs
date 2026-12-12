use dioxus::prelude::*;
use fgbudget_webui_view_assistant::AssistantPage;

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum DrawerState {
    #[default]
    Closed,
    Open,
    Full,
    Minimized,
}

impl DrawerState {
    pub(crate) fn is_open(self) -> bool {
        matches!(self, Self::Open | Self::Full)
    }
}

// CSS applies the same bounds after a window resize.
fn width(preferred: f64, viewport: f64) -> f64 {
    preferred.clamp(420.0, (viewport - 32.0).clamp(420.0, 960.0))
}

#[cfg(target_arch = "wasm32")]
fn viewport() -> f64 {
    web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|w| w.as_f64())
        .unwrap_or(960.0)
}
#[cfg(not(target_arch = "wasm32"))]
fn viewport() -> f64 {
    960.0
}

fn resize(mut selected: Signal<Option<f64>>, preferred: f64) {
    let next = width(preferred, viewport());
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let panel = web_sys::window()
            .and_then(|window| window.document())
            .and_then(|document| document.get_element_by_id("assistant-drawer"))
            .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(panel) = panel {
            // Set one CSS property: the document policy disallows inline style attributes.
            let _ = panel
                .style()
                .set_property("--assistant-width", &format!("{next}px"));
        }
    }
    selected.set(Some(next));
}

#[component]
pub(crate) fn Drawer(mut state: Signal<DrawerState>) -> Element {
    let current = state();
    let mut restored = use_signal(|| DrawerState::Open);
    let selected = use_signal(|| None::<f64>);
    let mut dragging = use_signal(|| false);
    let shown_width = width(selected().unwrap_or(viewport() * 0.52), viewport());
    let full = current == DrawerState::Full;
    let size_label = if full {
        "Restore Assistant"
    } else {
        "Full screen Assistant"
    };
    rsx! {
        aside {
            id: "assistant-drawer",
            class: "assistant-drawer",
            "data-full": full,
            hidden: !current.is_open(),
            "aria-label": "Budget assistant",
            if current == DrawerState::Open {
                div {
                    class: "assistant-grip",
                    role: "separator",
                    tabindex: "0",
                    "aria-label": "Resize Assistant",
                    "aria-orientation": "vertical",
                    "aria-controls": "assistant-drawer",
                    "aria-valuemin": "420",
                    "aria-valuemax": width(960.0, viewport()).to_string(),
                    "aria-valuenow": shown_width.round().to_string(),
                    onpointerdown: move |event| {
                        event.prevent_default();
                        dragging.set(true);
                    },
                    onkeydown: move |event| {
                        let target = match event.key() {
                            Key::ArrowLeft => shown_width + 32.0,
                            Key::ArrowRight => shown_width - 32.0,
                            Key::Home => 420.0,
                            Key::End => 960.0,
                            _ => return,
                        };
                        event.prevent_default();
                        resize(selected, target);
                    },
                }
            }
            header { class: "assistant-bar",
                strong { "Assistant" }
                button {
                    r#type: "button", "aria-label": "Minimize Assistant", title: "Minimize",
                    onclick: move |_| {
                        restored.set(current);
                        state.set(DrawerState::Minimized);
                    },
                    "−"
                }
                button {
                    r#type: "button", "aria-label": size_label, title: size_label,
                    onclick: move |_| state.set(if full { DrawerState::Open } else { DrawerState::Full }),
                    if full { "▣" } else { "⛶" }
                }
                button {
                    r#type: "button", "aria-label": "Close Assistant", title: "Close",
                    onclick: move |_| state.set(DrawerState::Closed), "×"
                }
            }
            AssistantPage {}
        }
        if dragging() {
            div {
                class: "assistant-drag",
                onpointermove: move |event| {
                    let screen = viewport();
                    let dragged = screen - 16.0 - event.client_coordinates().x;
                    resize(selected, dragged);
                },
                onpointerup: move |_| dragging.set(false),
                onpointercancel: move |_| dragging.set(false),
                onpointerleave: move |_| dragging.set(false),
            }
        }
        if current == DrawerState::Minimized {
            div { class: "assistant-tab",
                button {
                    r#type: "button", "aria-label": "Reopen Assistant",
                    onclick: move |_| state.set(restored()), "Assistant"
                }
                button {
                    r#type: "button", "aria-label": "Close Assistant tab",
                    onclick: move |_| state.set(DrawerState::Closed), "×"
                }
            }
        }
    }
}
