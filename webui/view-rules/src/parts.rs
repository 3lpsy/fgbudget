use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Options, Picks, TextInput};
use fgbudget_webui_money::{parse, plain};

/// What a rule's values choose from.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Choices {
    pub schedules: Picks,
    pub accounts: Options,
    pub transfer_accounts: Options,
    pub categories: Picks,
    pub payees: Picks,
}

pub(crate) fn with_blank(list: &Options) -> Options {
    std::iter::once((String::new(), "Choose".to_owned()))
        .chain(list.iter().cloned())
        .collect()
}

#[component]
pub(crate) fn Remove(
    #[props(into)] label: String,
    is_disabled: bool,
    onclick: EventHandler<()>,
) -> Element {
    rsx! {
        button { class: "icbtn", r#type: "button", "aria-label": "{label}", disabled: is_disabled, onclick: move |_| onclick.call(()),
            Glyph { icon: Icon::Close, size: IconSize::Small }
        }
    }
}

/// An amount condition's value. The rule holds minor units; this holds the text being typed
/// and hands on the amount whenever the text is one (and nothing while it is not).
#[component]
pub(crate) fn AmountValue(
    #[props(into)] id: String,
    #[props(into)] label: String,
    minor: String,
    onchange: EventHandler<String>,
) -> Element {
    let mut text = use_signal(|| minor.parse::<i64>().map(plain).unwrap_or_default());
    use_effect(use_reactive!(|minor| {
        let saved = minor.parse::<i64>().ok();
        if parse(&text.peek()).ok() != saved {
            text.set(saved.map(plain).unwrap_or_default());
        }
    }));
    rsx! {
        TextInput {
            id,
            label,
            value: text(),
            placeholder: "Negative for spending",
            oninput: move |typed: String| {
                onchange.call(parse(&typed).map(|amount| amount.to_string()).unwrap_or_default());
                text.set(typed);
            },
        }
    }
}
