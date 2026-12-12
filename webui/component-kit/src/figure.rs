use dioxus::prelude::*;
use fgbudget_webui_money::{amount, whole};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Accent,
    Warn,
    Negative,
}

impl Tone {
    fn class(self) -> &'static str {
        match self {
            Self::Plain => "tag",
            Self::Accent => "tag acc",
            Self::Warn => "tag warn",
            Self::Negative => "tag neg",
        }
    }
}

/// A small uppercase mark beside a name.
#[component]
pub fn Tag(#[props(default)] tone: Tone, children: Element) -> Element {
    rsx! {
        span { class: tone.class(), {children} }
    }
}

/// A category's balance. Negative is overspent: a minus sign and an outlined cell, so it
/// reads without color; zero recedes.
#[component]
pub fn Balance(minor: i64, has_cents: bool) -> Element {
    let text = if has_cents {
        amount(minor)
    } else {
        whole(minor)
    };
    rsx! {
        if minor < 0 {
            span { class: "n bal over",
                span { class: "vh", "Overspent " }
                b { "{text}" }
            }
        } else if minor == 0 {
            span { class: "n bal zero", "{text}" }
        } else {
            span { class: "n bal", "{text}" }
        }
    }
}

/// A thin bar filled to `percent`. Its width is an SVG attribute: no element carries a style.
#[component]
pub fn ProgressBar(percent: u8, #[props(into)] label: String) -> Element {
    let percent = percent.min(100);
    rsx! {
        svg { class: "bar", role: "img", "aria-label": "{label}: {percent} percent",
            rect { width: "{percent}%", height: "100%", rx: "3" }
        }
    }
}
