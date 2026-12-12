use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_money::{MINUS, flip_sign};

/// A one-line text field. `is_bare` drops the frame, for a field inside a sheet row. A field
/// without a visible label passes `label` for screen readers.
#[component]
pub fn TextInput(
    #[props(into)] id: String,
    #[props(into)] value: String,
    #[props(default)] placeholder: String,
    #[props(default = "text".to_owned(), into)] kind: String,
    icon: Option<Icon>,
    label: Option<String>,
    #[props(default)] is_bare: bool,
    #[props(default)] is_invalid: bool,
    #[props(default)] is_focused: bool,
    /// A datalist's id, for suggestions.
    list: Option<String>,
    oninput: EventHandler<String>,
    #[props(default)] onenter: EventHandler<()>,
) -> Element {
    let input = rsx! {
        input {
            id: "{id}",
            r#type: "{kind}",
            value: "{value}",
            placeholder: "{placeholder}",
            autocomplete: "off",
            spellcheck: "false",
            list,
            "aria-label": label,
            "aria-invalid": "{is_invalid}",
            oninput: move |event| oninput.call(event.value()),
            onkeydown: move |event| {
                if event.key() == Key::Enter {
                    onenter.call(());
                }
            },
            onmounted: move |element| async move {
                if is_focused {
                    let _ = element.set_focus(true).await;
                }
            },
        }
    };
    rsx! {
        if is_bare {
            {input}
        } else {
            div { class: if is_invalid { "inp bad" } else { "inp" },
                if let Some(icon) = icon {
                    Glyph { icon, size: IconSize::Small }
                }
                {input}
            }
        }
    }
}

/// An amount typed with a keyboard, for a table cell or a form. It keeps the text as typed;
/// the page parses it on commit. Enter commits, Escape cancels, leaving commits. `is_signed`
/// adds a sign key: a phone's decimal keypad has no minus.
#[component]
pub fn AmountInput(
    #[props(into)] id: String,
    #[props(into)] value: String,
    #[props(into)] label: String,
    /// Drawn as the table's inline editor instead of a framed field.
    #[props(default)]
    is_cell: bool,
    /// Without a frame, for a field inside a row that has its own.
    #[props(default)]
    is_bare: bool,
    #[props(default)] is_invalid: bool,
    #[props(default)] is_focused: bool,
    #[props(default)] is_signed: bool,
    oninput: EventHandler<String>,
    #[props(default)] oncommit: EventHandler<()>,
    #[props(default)] oncancel: EventHandler<()>,
) -> Element {
    let input = rsx! {
        input {
            id: "{id}",
            class: if is_cell { "edit n" } else { "n" },
            r#type: "text",
            inputmode: "decimal",
            value: "{value}",
            autocomplete: "off",
            "aria-label": "{label}",
            "aria-invalid": "{is_invalid}",
            oninput: move |event| oninput.call(event.value()),
            onkeydown: move |event| match event.key() {
                Key::Enter => {
                    oncommit.call(());
                }
                Key::Escape => {
                    // Kept from the sheet or page around it: Escape here only leaves the field.
                    event.stop_propagation();
                    oncancel.call(());
                }
                _ => {}
            },
            onblur: move |_| {
                if is_cell {
                    oncommit.call(());
                }
            },
            onmounted: move |element| async move {
                if is_focused {
                    let _ = element.set_focus(true).await;
                }
            },
        }
    };
    let typed = value.clone();
    let sign = rsx! {
        button {
            class: "sign",
            r#type: "button",
            "aria-label": "Change the sign of {label}",
            // Focus stays in the field, so a cell does not commit and the keypad stays up.
            onmousedown: move |event| event.prevent_default(),
            onclick: move |_| oninput.call(flip_sign(&typed)),
            "+/{MINUS}"
        }
    };
    rsx! {
        if !is_cell && !is_bare {
            div { class: if is_invalid { "inp bad" } else { "inp" },
                {input}
                if is_signed {
                    {sign}
                }
            }
        } else if is_signed {
            span { class: "signed", {input} {sign} }
        } else {
            {input}
        }
    }
}
