use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_transactions::toggled;
use fgbudget_webui_model::Id;

/// One row of a confirmation: what it is, a figure at the right and a line under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TickRow {
    pub id: Id,
    pub title: String,
    pub figure: String,
    pub detail: String,
}

/// The rows an answer is about to go to, each with a tick so some can be left out.
/// `left_out` holds the ids whose tick was taken off.
#[component]
pub(crate) fn TickList(rows: Vec<TickRow>, left_out: Signal<Vec<Id>>) -> Element {
    let mut left_out = left_out;
    rsx! {
        div { class: "pick confirm", role: "list",
            for row in rows {
                button {
                    key: "{row.id}",
                    class: "rw",
                    r#type: "button",
                    role: "checkbox",
                    "aria-checked": "{!left_out().contains(&row.id)}",
                    onclick: {
                        let id = row.id.clone();
                        move |_| {
                            let next = toggled(&left_out(), &id);
                            left_out.set(next);
                        }
                    },
                    span { class: "p trunc",
                        span { class: if left_out().contains(&row.id) { "ck" } else { "ck on" }, "aria-hidden": "true",
                            if !left_out().contains(&row.id) {
                                Glyph { icon: Icon::Check, size: IconSize::Small }
                            }
                        }
                        "{row.title}"
                    }
                    span { class: "r n", "{row.figure}" }
                    span { class: "c trunc", "{row.detail}" }
                }
            }
        }
    }
}
