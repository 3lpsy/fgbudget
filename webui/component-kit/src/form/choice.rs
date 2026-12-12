use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};

/// What a select or a segmented control offers: each value and its label.
pub type Options = Vec<(String, String)>;

/// Options from anything that yields a value and a label.
pub fn options<V: Into<String>, L: Into<String>>(
    pairs: impl IntoIterator<Item = (V, L)>,
) -> Options {
    pairs
        .into_iter()
        .map(|(value, label)| (value.into(), label.into()))
        .collect()
}

/// A choice from a list, as the browser's own select. `is_bare` drops the frame, for a
/// select inside a sheet row, a chip or a table line.
#[component]
pub fn Select(
    #[props(into)] id: String,
    #[props(into)] label: String,
    options: Options,
    #[props(into)] value: String,
    #[props(default)] is_bare: bool,
    onchange: EventHandler<String>,
) -> Element {
    let select = rsx! {
        select {
            id: "{id}",
            "aria-label": "{label}",
            onchange: move |event| onchange.call(event.value()),
            for (option_value, option_label) in options.iter() {
                option {
                    key: "{option_value}",
                    value: "{option_value}",
                    selected: *option_value == value,
                    "{option_label}"
                }
            }
        }
    };
    rsx! {
        if is_bare {
            {select}
        } else {
            div { class: "inp",
                {select}
                Glyph { icon: Icon::Down, size: IconSize::Small }
            }
        }
    }
}

/// Two to four choices side by side, one of them on.
#[component]
pub fn Segmented(
    #[props(into)] label: String,
    options: Options,
    #[props(into)] value: String,
    onchange: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "seg", role: "radiogroup", "aria-label": "{label}",
            for (option_value, option_label) in options {
                button {
                    key: "{option_value}",
                    r#type: "button",
                    role: "radio",
                    "aria-checked": "{option_value == value}",
                    onclick: move |_| onchange.call(option_value.clone()),
                    "{option_label}"
                }
            }
        }
    }
}

/// An on or off switch. `label` is its name; the visible text sits beside it.
#[component]
pub fn Toggle(#[props(into)] label: String, is_on: bool, onchange: EventHandler<bool>) -> Element {
    rsx! {
        button {
            class: "sw",
            r#type: "button",
            role: "switch",
            "aria-checked": "{is_on}",
            "aria-label": "{label}",
            onclick: move |_| onchange.call(!is_on),
            i { "aria-hidden": "true" }
        }
    }
}
