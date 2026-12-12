use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon};

/// One choice of a "..." menu. Copy, so each button's handler holds its own.
#[derive(Clone, Copy, PartialEq)]
pub struct MenuItem {
    pub label: &'static str,
    pub is_danger: bool,
    pub onpick: EventHandler<()>,
}

impl MenuItem {
    pub fn new(label: &'static str, onpick: EventHandler<()>) -> Self {
        Self {
            label,
            is_danger: false,
            onpick,
        }
    }

    pub fn danger(label: &'static str, onpick: EventHandler<()>) -> Self {
        Self {
            label,
            is_danger: true,
            onpick,
        }
    }
}

/// The "..." button and the menu it opens. A pick closes it, and so do Escape and a press
/// beside it.
#[component]
pub fn MoreMenu(#[props(into)] label: String, items: Vec<MenuItem>) -> Element {
    let mut is_open = use_signal(|| false);
    if items.is_empty() {
        return rsx! {};
    }
    rsx! {
        div { class: "rmw",
            button {
                class: "icbtn",
                r#type: "button",
                "aria-label": "{label}",
                title: "More",
                "aria-haspopup": "menu",
                "aria-expanded": "{is_open()}",
                onclick: move |_| {
                    let now = *is_open.peek();
                    is_open.set(!now);
                },
                Glyph { icon: Icon::Dots }
            }
            if is_open() {
                div { class: "rms", onclick: move |_| is_open.set(false) }
                div {
                    class: "rmenu",
                    role: "menu",
                    "aria-label": "{label}",
                    tabindex: "-1",
                    onmounted: move |element| async move {
                        let _ = element.set_focus(true).await;
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Escape {
                            is_open.set(false);
                        }
                    },
                    for item in items {
                        button {
                            key: "{item.label}",
                            class: if item.is_danger { "dan" } else { "" },
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| {
                                is_open.set(false);
                                item.onpick.call(());
                            },
                            "{item.label}"
                        }
                    }
                }
            }
        }
    }
}
