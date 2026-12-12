use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};

/// The search field. Enter searches, Escape empties it and shows everything again.
#[component]
pub(crate) fn SearchField(
    value: String,
    oninput: EventHandler<String>,
    onenter: EventHandler<()>,
    onclear: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "inp",
            Glyph { icon: Icon::Search, size: IconSize::Small }
            input {
                id: "log-text",
                r#type: "search",
                value: "{value}",
                placeholder: "Search the log",
                autocomplete: "off",
                spellcheck: "false",
                "enterkeyhint": "search",
                "aria-label": "Search the log, Enter to search, Escape to clear",
                oninput: move |event| oninput.call(event.value()),
                onkeydown: move |event| match event.key() {
                    Key::Enter => onenter.call(()),
                    Key::Escape => onclear.call(()),
                    _ => {}
                },
            }
        }
    }
}

/// The range of time the log is read in, as a chip that a press takes away.
#[component]
pub(crate) fn RangeChip(words: String, onremove: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "lchip",
            r#type: "button",
            id: "log-range",
            "aria-label": "{words}. Show any time again",
            title: "Show any time again",
            onclick: move |_| onremove.call(()),
            "{words}"
            Glyph { icon: Icon::Close, size: IconSize::Small }
        }
    }
}

/// The request the log is narrowed to, as a chip that a press takes away.
#[component]
pub(crate) fn RequestChip(id: String, onremove: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "lchip",
            r#type: "button",
            "data-request-filter": "{id}",
            "aria-label": "Stop showing only request {id}",
            title: "Show every request again",
            onclick: move |_| onremove.call(()),
            "Request"
            span { class: "code", "{id}" }
            Glyph { icon: Icon::Close, size: IconSize::Small }
        }
    }
}
