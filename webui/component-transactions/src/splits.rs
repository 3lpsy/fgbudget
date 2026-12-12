use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{AmountInput, Button, ButtonKind, Picker, Picks};
use fgbudget_webui_money::amount;

use crate::draft::{Draft, SplitDraft};

/// The parts of a split: a category and an amount each, and what is still left to place.
#[component]
pub(crate) fn SplitEditor(draft: Signal<Draft>, categories: Picks) -> Element {
    let mut draft = draft;
    let current = draft();
    let left = current.split_left();
    let status = match left {
        Some(0) => "Adds up".to_owned(),
        Some(left) if left > 0 => format!("{} left to place", amount(left)),
        Some(left) => format!("{} too much", amount(-left)),
        None => "A part is not an amount".to_owned(),
    };
    rsx! {
        div { class: "splits", role: "group", "aria-label": "Split",
            for (index, split) in current.splits.iter().enumerate() {
                div { key: "{index}", class: "splitrow",
                    Picker {
                        recent_name: "category",
                        id: "split-category-{index}",
                        label: "Category of part {index + 1}",
                        options: categories.clone(),
                        value: split.category_id.clone(),
                        is_bare: true,
                        onchange: move |category_id| {
                            if let Some(part) = draft.write().splits.get_mut(index) {
                                part.category_id = category_id;
                            }
                        },
                    }
                    AmountInput {
                        id: "split-amount-{index}",
                        value: split.amount.clone(),
                        label: "Amount of part {index + 1}",
                        is_bare: true,
                        is_signed: true,
                        oninput: move |text| {
                            if let Some(part) = draft.write().splits.get_mut(index) {
                                part.amount = text;
                            }
                        },
                    }
                    button {
                        class: "icbtn",
                        r#type: "button",
                        "aria-label": "Remove part {index + 1}",
                        disabled: current.splits.len() <= 2,
                        onclick: move |_| {
                            let mut form = draft.write();
                            if index < form.splits.len() {
                                form.splits.remove(index);
                            }
                        },
                        Glyph { icon: Icon::Close, size: IconSize::Small }
                    }
                }
            }
            div { class: if left == Some(0) { "splitsum" } else { "splitsum bad" }, role: "status",
                span { id: "split-status", "{status}" }
                Button {
                    kind: ButtonKind::Quiet,
                    icon: Icon::Plus,
                    onclick: move |_| draft.write().splits.push(SplitDraft::default()),
                    "Add part"
                }
            }
        }
    }
}
