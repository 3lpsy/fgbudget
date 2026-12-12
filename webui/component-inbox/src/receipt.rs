use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem, Picker, Picks, picks_after};
use fgbudget_webui_model::{Receipt, Resolution};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::answer::resolve;
use crate::splits::receipt_splits;

/// A receipt matched to a charge: its lines, each with a category to confirm or change, and
/// whether the total matches. Split by it, keep the charge whole, or say it is not a match.
#[component]
pub(crate) fn ReceiptBody(
    id: String,
    charge: i64,
    receipt: Receipt,
    categories: Picks,
    is_compact: bool,
) -> Element {
    let api = use_api();
    let mut chosen = use_signal(|| {
        receipt
            .lines
            .iter()
            .map(|line| line.category_id.clone())
            .collect::<Vec<_>>()
    });
    let count = receipt.lines.len();
    let difference = charge.abs() - receipt.total;
    let picker = picks_after("", "No category", &categories);
    let (write, mut is_filed) = (use_write(), use_signal(|| false));
    // Filed: the card waits for the inbox to drop it and takes no second answer meanwhile.
    let filed = use_callback(move |()| is_filed.set(true));
    let is_answering = write.is_busy() || is_filed();
    let (split_id, split_receipt) = (id.clone(), receipt.clone());
    let split = move |_| {
        if *is_filed.peek() {
            return;
        }
        let splits = receipt_splits(charge, &split_receipt, &chosen.peek());
        let said = format!("Split in {count}");
        let resolution = Resolution::SplitByReceipt { splits };
        resolve(api, write, split_id.clone(), resolution, said, filed);
    };
    let other_id = id.clone();
    let answer = use_callback(move |resolution: Resolution| {
        if *is_filed.peek() {
            return;
        }
        let said = if resolution == Resolution::RejectReceipt {
            "Receipt set aside"
        } else {
            "Kept as one"
        };
        resolve(api, write, other_id.clone(), resolution, said, filed);
    });
    if is_compact {
        let parts: Vec<String> = receipt
            .lines
            .iter()
            .map(|line| {
                format!(
                    "{} {}",
                    line.category_name.as_deref().unwrap_or("No category"),
                    amount(line.amount)
                )
            })
            .collect();
        return rsx! {
            div { class: "meta", "{count} items: {parts.join(\", \")}" }
            FormProblem { text: write.problem() }
            div { class: "acts",
                Button { is_busy: is_answering, onclick: split, "Split in {count}" }
                Button { kind: ButtonKind::Quiet, is_disabled: is_answering, onclick: move |_| answer.call(Resolution::KeepWhole { category_id: None }), "Keep as one" }
            }
        };
    }
    rsx! {
        div { class: "meta", "Emailed receipt, {count} items. Split this transaction by category?" }
        div { class: "lines",
            for (index, line) in receipt.lines.iter().enumerate() {
                div { key: "{index}", class: "ln",
                    span { class: "trunc", "{line.description}" }
                    span { class: "cat",
                        Picker {
                            recent_name: "category",
                            id: "line-{id}-{index}",
                            label: "Category of {line.description}",
                            options: picker.clone(),
                            value: chosen().get(index).cloned().flatten().unwrap_or_default(),
                            is_bare: true,
                            onchange: move |category_id: String| {
                                if let Some(slot) = chosen.write().get_mut(index) {
                                    *slot = (!category_id.is_empty()).then_some(category_id);
                                }
                            },
                        }
                        Glyph { icon: Icon::Down, size: IconSize::Small }
                    }
                    span { class: "n", "{amount(line.amount)}" }
                }
            }
            if receipt.extra != 0 {
                div { class: "ln",
                    span { class: "trunc dim", "Shipping and tax" }
                    span { class: "cat plain", "Spread across items" }
                    span { class: "n dim", "{amount(receipt.extra)}" }
                }
            }
            div { class: "ln sum",
                span { "Total" }
                if difference == 0 {
                    span { class: "cat plain",
                        Glyph { icon: Icon::Check, size: IconSize::Small }
                        " Matches the charge"
                    }
                } else {
                    span { class: "cat plain warn",
                        Glyph { icon: Icon::Alert, size: IconSize::Small }
                        " Off by {amount(difference.abs())}"
                    }
                }
                span { class: "n", "{amount(receipt.total)}" }
            }
        }
        FormProblem { text: write.problem() }
        div { class: "acts",
            Button { is_busy: is_answering, onclick: split, "Split in {count}" }
            Button { kind: ButtonKind::Quiet, is_disabled: is_answering, onclick: move |_| answer.call(Resolution::KeepWhole { category_id: None }), "Keep as one" }
            Button { kind: ButtonKind::Quiet, is_disabled: is_answering, onclick: move |_| answer.call(Resolution::RejectReceipt), "Not a match" }
        }
    }
}
