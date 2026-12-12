use dioxus::prelude::*;
use fgbudget_webui_component_kit::Tag;
use fgbudget_webui_model::{Date, MergeCandidate, MergeSource, Transaction};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

/// The line under a payee in a merge: when and in which account.
pub(crate) fn where_line(transaction: &Transaction, today: Date, is_counterpart: bool) -> String {
    let place = format!(
        "{}, {}",
        transaction.date.label(today),
        transaction.account_name
    );
    if is_counterpart {
        format!("{place}, other side of the transfer")
    } else {
        place
    }
}

/// How far a candidate is from the transaction asked about; nothing for the same amount on
/// the same day.
pub(crate) fn off_line(candidate: &MergeCandidate) -> Option<String> {
    let days = match candidate.days_apart {
        0 => "same day".to_owned(),
        1 => "1 day apart".to_owned(),
        days => format!("{days} days apart"),
    };
    match (candidate.amount_off, candidate.days_apart) {
        (0, 0) => None,
        (0, _) => Some(format!("Same amount, {days}")),
        (off, _) => Some(format!("{} off, {days}", amount(off))),
    }
}

/// One side of a merge inside a row: the payee and where it is, where it came from when
/// that is known, and its amount. `off` is how far it is from the other side.
#[component]
pub fn MergeSide(
    transaction: Transaction,
    source: Option<MergeSource>,
    #[props(default)] is_counterpart: bool,
    /// It lies in another account and would be the other half of a transfer.
    #[props(default)]
    is_other_account: bool,
    off: Option<String>,
) -> Element {
    let today = use_api().clock().today;
    let payee = if transaction.payee_name.is_empty() {
        "No payee"
    } else {
        transaction.payee_name.as_str()
    };
    let place = where_line(&transaction, today, is_counterpart);
    let place = if is_other_account {
        format!("{place}, other account")
    } else {
        place
    };
    // The bank's own are known by themselves; a phone from a hand only the server tells.
    let source = source.or(transaction.imported.then_some(MergeSource::Bank));
    rsx! {
        span { class: "p trunc", "{payee}" }
        span { class: "r",
            if let Some(source) = source {
                Tag { "{source.label()}" }
            }
            span { class: "n", "{amount(transaction.amount)}" }
        }
        span { class: "c", "{place}" }
        if let Some(off) = off {
            span { class: "c off", "{off}" }
        }
    }
}

/// What a list row says beside its account: that others were merged into it, that it is a
/// recurring item's charge, and that received mail is tied to it. A linked transfer needs no
/// mark; it reads as the transfer it is.
#[component]
pub(crate) fn RowMarks(is_merged: bool, is_recurring: bool, is_from_mail: bool) -> Element {
    rsx! {
        if is_merged {
            Tag { "Merged" }
        }
        if is_recurring {
            Tag { "Recurring" }
        }
        if is_from_mail {
            Tag { "From mail" }
        }
    }
}
