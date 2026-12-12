use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon};
use fgbudget_webui_money::{Key as PadKey, MINUS, style};

/// The amount being typed, large, with a caret after it. It takes the keyboard too: digits,
/// the point and Backspace go to `onkey`, as the pad's keys do.
#[component]
pub fn PadAmount(
    #[props(into)] text: String,
    is_negative: bool,
    onkey: EventHandler<PadKey>,
) -> Element {
    let sign = if is_negative {
        MINUS.to_string()
    } else {
        "+".to_owned()
    };
    let symbol = style().symbol().to_owned();
    rsx! {
        div {
            class: "amt",
            role: "textbox",
            tabindex: "0",
            "aria-label": "Amount {sign}{text}",
            onkeydown: move |event| match event.key() {
                Key::Character(typed) => match typed.as_str() {
                    "." | "," => onkey.call(PadKey::Point),
                    digit => {
                        if let Ok(digit) = digit.parse::<u8>() {
                            onkey.call(PadKey::Digit(digit));
                        }
                    }
                },
                Key::Backspace => onkey.call(PadKey::Back),
                _ => {}
            },
            small { "aria-hidden": "true", "{sign}{symbol}" }
            u { "aria-hidden": "true", "{text}" }
        }
    }
}

/// The number pad. Digits, the point and backspace go to `onkey`; the tall key saves.
/// `side` is the key above Save and `onsign` flips between money out and money in.
#[component]
pub fn NumberPad(
    onkey: EventHandler<PadKey>,
    #[props(default = "Save".to_owned(), into)] save_label: String,
    #[props(default)] is_saving: bool,
    onsave: EventHandler<()>,
    #[props(default = "Split".to_owned(), into)] side_label: String,
    onside: Option<EventHandler<()>>,
    onsign: Option<EventHandler<()>>,
) -> Element {
    let point = style().decimal_mark();
    let digit = move |value: u8| {
        rsx! {
            button { r#type: "button", onclick: move |_| onkey.call(PadKey::Digit(value)), "{value}" }
        }
    };
    rsx! {
        div { class: "pad", role: "group", "aria-label": "Number pad",
            {digit(1)}
            {digit(2)}
            {digit(3)}
            button {
                class: "k2",
                r#type: "button",
                "aria-label": "Delete the last digit",
                onclick: move |_| onkey.call(PadKey::Back),
                Glyph { icon: Icon::Backspace }
            }
            {digit(4)}
            {digit(5)}
            {digit(6)}
            button {
                class: "k2",
                r#type: "button",
                disabled: onside.is_none(),
                onclick: move |_| {
                    if let Some(onside) = onside {
                        onside.call(());
                    }
                },
                "{side_label}"
            }
            {digit(7)}
            {digit(8)}
            {digit(9)}
            button { class: "go", r#type: "button", disabled: is_saving, onclick: move |_| onsave.call(()), "{save_label}" }
            button {
                class: "k2",
                r#type: "button",
                "aria-label": "Switch between money out and money in",
                disabled: onsign.is_none(),
                onclick: move |_| {
                    if let Some(onsign) = onsign {
                        onsign.call(());
                    }
                },
                "+/{MINUS}"
            }
            {digit(0)}
            button { r#type: "button", "aria-label": "Decimal point", onclick: move |_| onkey.call(PadKey::Point), "{point}" }
        }
    }
}
