use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Tag, Tone};
use fgbudget_webui_provider_backend::use_api;

use super::state::{Ground, use_can_suggest, use_suggesting};
use super::words::{Asked, Line, line_for};
use crate::draft::Draft;

/// The sparkle beside the category field: asks the model what this transaction is for. It
/// is there only on a server that has the model, and Alt+S presses it.
#[component]
pub(crate) fn SuggestButton(
    draft: Signal<Draft>,
    default_account: String,
    /// The categories the field offers.
    known: Vec<String>,
) -> Element {
    let (api, suggesting) = (use_api(), use_suggesting());
    let can_suggest = use_can_suggest();
    use_drop(move || suggesting.leave());
    if !can_suggest || suggesting.is_off() {
        return rsx! {};
    }
    suggesting.stand_on(Ground {
        default_account,
        known,
    });
    let is_busy = suggesting.is_busy();
    rsx! {
        button {
            class: "sugbtn",
            id: "tx-suggest",
            r#type: "button",
            "aria-label": "Suggest a category",
            "aria-busy": "{is_busy}",
            title: "Suggest a category (Alt+S)",
            disabled: is_busy,
            onclick: move |_| suggesting.ask(api, draft),
            if is_busy {
                span { class: "spin", "aria-hidden": "true" }
            } else {
                Glyph { icon: Icon::Spark, size: IconSize::Small }
            }
        }
    }
}

/// The line under the category field once the model was asked: what it suggests and how
/// sure it is, the way to take a suggestion the field does not hold, or why there is none.
#[component]
pub(crate) fn SuggestLine(draft: Signal<Draft>, known: Vec<String>) -> Element {
    let suggesting = use_suggesting();
    let mut draft = draft;
    let asked = suggesting.asked();
    let chosen = draft.read().category_id.clone();
    let Some(line) = line_for(&asked, &chosen, &known) else {
        return rsx! {};
    };
    let offered = match &asked {
        Asked::Answered(suggested) => suggested.category_id.clone(),
        _ => None,
    };
    rsx! {
        match line {
            Line::Waiting => rsx! {
                p { class: "hint suggested", id: "tx-suggested", role: "status", "Asking the model\u{2026}" }
            },
            Line::Failed(why) => rsx! {
                p { class: "hint warn suggested", id: "tx-suggested", role: "status", "{why}" }
            },
            Line::Nothing(reason) => rsx! {
                p { class: "hint suggested", id: "tx-suggested", role: "status", "{reason}" }
            },
            Line::Category { text, is_sure, can_use } => rsx! {
                p { class: "hint suggested", id: "tx-suggested", role: "status",
                    span { class: "sugtext",
                        "{text}"
                        Tag { tone: if is_sure { Tone::Accent } else { Tone::Plain },
                            if is_sure { "sure" } else { "not sure" }
                        }
                    }
                    if can_use {
                        button {
                            class: "btn q",
                            id: "tx-use-suggestion",
                            r#type: "button",
                            onclick: move |_| {
                                if let Some(id) = offered.clone() {
                                    draft.write().category_id = id;
                                }
                            },
                            "Use suggestion"
                        }
                    }
                }
            },
        }
    }
}
