use dioxus::prelude::*;

use crate::icon::Icon;

/// How large an icon is drawn. The stylesheet holds the pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IconSize {
    Small,
    #[default]
    Regular,
    Large,
    Huge,
}

impl IconSize {
    fn class(self) -> &'static str {
        match self {
            Self::Small => "ic s",
            Self::Regular => "ic",
            Self::Large => "ic l",
            Self::Huge => "ic xl",
        }
    }
}

/// One icon. Decoration only: the control around it carries the name.
#[component]
pub fn Glyph(icon: Icon, #[props(default)] size: IconSize) -> Element {
    rsx! {
        svg { class: size.class(), view_box: "0 0 24 24", "aria-hidden": "true",
            path { d: icon.path() }
        }
    }
}

/// The mark and the product name.
#[component]
pub fn Brand() -> Element {
    rsx! {
        div { class: "brand",
            i { "aria-hidden": "true" }
            "fgbudget"
        }
    }
}
