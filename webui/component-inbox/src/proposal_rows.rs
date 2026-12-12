use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_model::{ProposalPreview, ProposalRow};
use fgbudget_webui_money::amount;

use crate::proposal_words::{more_words, row_label, side_words, skip_words, where_words};

#[component]
fn Row(row: ProposalRow) -> Element {
    let place = where_words(&row);
    let before = side_words(row.before.as_deref(), row.before_amount);
    let after = side_words(row.after.as_deref(), row.after_amount);
    let (has_before, has_after) = (before.is_some(), after.is_some());
    rsx! {
        div { class: if row.skipped.is_some() { "pr skip" } else { "pr" }, role: "row",
            span { class: "w", role: "cell",
                span { class: "p", "{row_label(&row)}" }
                if let Some(minor) = row.amount {
                    span { class: "n", "{amount(minor)}" }
                }
                if !place.is_empty() {
                    span { class: "m", "{place}" }
                }
            }
            span { class: "ch",
                if let Some(reason) = &row.skipped {
                    span { class: "sk", role: "cell", "{skip_words(reason)}" }
                } else {
                    span { class: "f", role: "cell", "{row.field}" }
                    // Nothing before is set back, so what it becomes leads.
                    span { class: if has_before { "b" } else { "b none" }, role: "cell",
                        if let Some(words) = &before {
                            "{words}"
                        } else {
                            "None"
                        }
                    }
                    span { class: if has_after { "a" } else { "a none" }, role: "cell",
                        span { class: "to", "aria-hidden": "true",
                            Glyph { icon: Icon::Right, size: IconSize::Small }
                        }
                        if let Some(words) = &after {
                            "{words}"
                        } else {
                            "Removed"
                        }
                    }
                }
            }
        }
    }
}

/// What a proposal would change, row by row: grouped rows on a phone, a table of what,
/// field, before and after on a desktop. Skipped rows are set back and say why.
#[component]
pub fn ProposalRows(preview: ProposalPreview) -> Element {
    rsx! {
        div { class: "prows", role: "table", "aria-label": "What it would change",
            div { class: "prh", role: "row",
                span { role: "columnheader", "What" }
                span { role: "columnheader", "Field" }
                span { role: "columnheader", "Before" }
                span { role: "columnheader", "After" }
            }
            for (index, row) in preview.rows.into_iter().enumerate() {
                Row { key: "{index}", row }
            }
            if preview.more > 0 {
                p { class: "meta rest", "{more_words(preview.more)}" }
            }
        }
    }
}
