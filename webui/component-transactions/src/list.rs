use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_model::{Date, MergeKind, Transaction, TransactionSort};
use fgbudget_webui_money::{amount, signed};
use fgbudget_webui_provider_backend::use_api;

use crate::editor::use_editor;
use crate::merge::RowMarks;
use crate::select::use_selection;

/// Consecutive transactions of one day, with the day's sum. The list arrives newest first.
pub fn day_groups(transactions: &[Transaction]) -> Vec<(Date, i64, Vec<Transaction>)> {
    let mut groups: Vec<(Date, i64, Vec<Transaction>)> = Vec::new();
    for transaction in transactions {
        match groups.last_mut() {
            Some((date, sum, list)) if *date == transaction.date => {
                *sum += transaction.amount;
                list.push(transaction.clone());
            }
            _ => groups.push((
                transaction.date,
                transaction.amount,
                vec![transaction.clone()],
            )),
        }
    }
    groups
}

/// What stands under the payee: the category, or what the transaction is instead of one.
fn category_line(transaction: &Transaction, is_payment: bool) -> Element {
    if transaction.is_transfer() {
        return rsx! {
            span { class: "c",
                Glyph { icon: Icon::Swap, size: IconSize::Small }
                if is_payment { " Credit payment" } else { " Transfer" }
                if let Some(category) = &transaction.category_name { " · {category}" }
            }
        };
    }
    if transaction.is_split() {
        let names: Vec<&str> = transaction
            .splits
            .iter()
            .map(|split| split.category_name.as_deref().unwrap_or("No category"))
            .collect();
        return rsx! {
            span { class: "c trunc",
                Glyph { icon: Icon::Split, size: IconSize::Small }
                " Split in {names.len()}: {names.join(\", \")}"
            }
        };
    }
    if transaction.needs_category {
        return rsx! {
            span { class: "c todo",
                Glyph { icon: Icon::Alert, size: IconSize::Small }
                " Needs a category"
            }
        };
    }
    let name = transaction.category_name.clone().unwrap_or_default();
    rsx! {
        span { class: "c trunc", "{name}" }
    }
}

/// One transaction: payee and category on the left, amount and account on the right. A press
/// opens it in the sheet.
#[component]
pub fn TransactionRow(
    transaction: Transaction,
    #[props(default)] show_date: bool,
    content: Option<Element>,
    onread: Option<EventHandler<Transaction>>,
) -> Element {
    let editor = use_editor();
    let accounts = fgbudget_webui_hook_resource::use_account_directory().loaded();
    let can_write = use_api().is_writer();
    let merger = use_selection();
    let payee = if transaction.payee_name.is_empty() {
        "No payee".to_owned()
    } else {
        transaction.payee_name.clone()
    };
    let meta = if transaction.pending {
        format!("{}, pending", transaction.account_name)
    } else {
        transaction.account_name.clone()
    };
    let opened = transaction.clone();
    let held_id = transaction.id.clone();
    let is_picking = merger.is_picking();
    let is_picked = is_picking && merger.picked().contains(&transaction.id);
    let class = match (transaction.pending, is_picking) {
        (true, true) => "tx pending picking",
        (true, false) => "tx pending",
        (false, true) => "tx picking",
        (false, false) => "tx",
    };
    rsx! {
        button {
            class,
            r#type: "button",
            disabled: !can_write && onread.is_none(),
            "aria-pressed": is_picking.then(|| is_picked.to_string()),
            // A finger that rests on a row selects it; a scroll or a lift is no hold.
            onpointerdown: move |event| {
                if can_write && event.pointer_type() != "mouse" {
                    merger.touch(held_id.clone());
                }
            },
            onpointerup: move |_| merger.lift(),
            onpointercancel: move |_| merger.lift(),
            onpointerleave: move |_| merger.lift(),
            // While rows are picked a press picks, as does one with a modifier held; else it opens.
            onclick: move |event| {
                if !can_write {
                    if let Some(onread) = onread { onread.call(opened.clone()); }
                    return;
                }
                let modifiers = event.modifiers();
                let is_modified = modifiers.ctrl() || modifiers.meta() || modifiers.shift();
                let is_taken = merger.pick(&opened.id, modifiers.shift()) || (is_modified && merger.start_with(&opened.id));
                if !is_taken {
                    editor.edit(opened.clone());
                }
            },
            if is_picking {
                span { class: if is_picked { "ck on" } else { "ck" }, "aria-hidden": "true",
                    if is_picked {
                        Glyph { icon: Icon::Check, size: IconSize::Small }
                    }
                }
            }
            if let Some(content) = content {
                {content}
            } else {
                span { class: "p trunc", "{payee}"
                    if show_date { small { class: "posted-day wide-day", "{transaction.date.with_year()}" } }
                }
                if transaction.amount > 0 {
                    span { class: "n a in", "{signed(transaction.amount)}" }
                } else {
                    span { class: "n a", "{amount(transaction.amount)}" }
                }
                {category_line(&transaction, transaction.is_credit_payment(&accounts))}
                span { class: "n m", "{meta}"
                    if show_date { small { class: "posted-day narrow-day", " · {transaction.date.short()}" } }
                    RowMarks {
                        is_merged: transaction.merged.is_some_and(|merged| merged.kind == MergeKind::Merge),
                        is_recurring: transaction.recurring_id.is_some(),
                        is_from_mail: transaction.mail_id.is_some(),
                    }
                }
            }
        }
    }
}

/// Transactions under a heading per day with the day's sum.
#[component]
pub fn TransactionList(
    transactions: Vec<Transaction>,
    #[props(default)] sort: TransactionSort,
) -> Element {
    match sort {
        TransactionSort::Amount => {
            return rsx! {
                for transaction in transactions {
                    TransactionRow { key: "{transaction.id}", transaction, show_date: true }
                }
            };
        }
        TransactionSort::CategorizedAt => {
            return rsx! { crate::categorized::CategorizedDays { transactions } };
        }
        TransactionSort::Date => {}
    }
    let today = use_api().clock().today;
    rsx! {
        for (date, sum, list) in day_groups(&transactions) {
            section { key: "{date}", "aria-label": "{date.label(today)}",
                h2 { class: "day",
                    span { "{date.label(today)}" }
                    span { class: "n", "{signed(sum)}" }
                }
                for transaction in list {
                    TransactionRow { key: "{transaction.id}", transaction }
                }
            }
        }
    }
}
