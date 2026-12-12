use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::Picks;
use fgbudget_webui_model::{InboxItem, InboxKind, MergeKind};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

use fgbudget_webui_component_transactions::{Selection, TransferForm};

use crate::categorize::CategorizeBody;
use crate::duplicate::DuplicateBody;
use crate::receipt::ReceiptBody;
use crate::rescan::RescanButton;

/// One inbox item: what it is, the transaction, the proposal, then the answers. `is_compact`
/// is the budget rail's shorter form. `categories` is what Change and the receipt lines offer.
/// With a `selection`, a hold or a press with a modifier selects the card, and while cards
/// are selected a card is one press target with no answers of its own.
#[component]
pub fn InboxCard(
    item: InboxItem,
    categories: Picks,
    #[props(default)] is_compact: bool,
    selection: Option<Selection>,
    /// The other waiting items of this one's payee, which "Accept always" files with it.
    #[props(default)]
    siblings: Vec<InboxItem>,
) -> Element {
    let api = use_api();
    let today = api.clock().today;
    let accounts = fgbudget_webui_hook_resource::use_account_directory().loaded();
    let mut transfer = use_signal(|| None::<bool>);
    let transaction = &item.transaction;
    let (icon, kind, title) = match &item.kind {
        InboxKind::Categorize { .. } => (Icon::Spark, "Categorize", transaction.payee_name.clone()),
        InboxKind::Receipt { receipt } => (
            Icon::Receipt,
            "Receipt matched",
            match &receipt.reference {
                Some(reference) => format!("{} {reference}", receipt.merchant),
                None => receipt.merchant.clone(),
            },
        ),
        InboxKind::Duplicate {
            link: MergeKind::Transfer,
            ..
        } => (
            Icon::Swap,
            "Possible transfer",
            transaction.payee_name.clone(),
        ),
        InboxKind::Duplicate { .. } => (
            Icon::Duplicate,
            "Possible duplicate",
            transaction.payee_name.clone(),
        ),
    };
    let when = if is_compact {
        transaction.date.label(today)
    } else {
        format!(
            "{}, {}",
            transaction.date.label(today),
            transaction.account_name
        )
    };
    let is_picking = selection.is_some_and(Selection::is_picking);
    if let (true, Some(selection)) = (is_picking, selection) {
        let is_picked = selection.picked().contains(&item.id);
        let (id, held_id) = (item.id.clone(), item.id.clone());
        let suggested = item
            .sure_suggestion()
            .map(|suggestion| suggestion.category_name.clone());
        return rsx! {
            article { class: "item picking", "aria-label": "{kind}: {title}",
                button {
                    class: "pickrow",
                    r#type: "button",
                    "aria-pressed": "{is_picked}",
                    // A new finger: the click that follows is its own, not the end of the hold.
                    onpointerdown: move |_| selection.touch(held_id.clone()),
                    onclick: move |event| {
                        selection.pick(&id, event.modifiers().shift());
                    },
                    span { class: if is_picked { "ck on" } else { "ck" }, "aria-hidden": "true",
                        if is_picked {
                            Glyph { icon: Icon::Check, size: IconSize::Small }
                        }
                    }
                    span { class: "kind",
                        Glyph { icon, size: IconSize::Small }
                        "{kind}"
                        span { class: "when", "{when}" }
                    }
                    span { class: "head",
                        span { class: "trunc", "{title}" }
                        span { class: "n", "{amount(transaction.amount)}" }
                    }
                    if let Some(name) = suggested {
                        span { class: "meta", "Suggested: {name}" }
                    }
                }
            }
        };
    }
    let suggested = transaction.is_credit_payment_suggestion(&accounts);
    let is_transfer_choice = api.is_writer() && transfer().unwrap_or(suggested);
    let (held, started) = (item.id.clone(), item.id.clone());
    rsx! {
        article {
            class: "item",
            "aria-label": "{kind}: {title}",
            // A finger that rests on a card selects it; so does a press with a modifier held.
            onpointerdown: move |event| {
                if let (Some(selection), false) = (selection, event.pointer_type() == "mouse") {
                    selection.touch(held.clone());
                }
            },
            onpointerup: move |_| {
                if let Some(selection) = selection {
                    selection.lift();
                }
            },
            onpointercancel: move |_| {
                if let Some(selection) = selection {
                    selection.lift();
                }
            },
            onclick: move |event| {
                let modifiers = event.modifiers();
                if let (Some(selection), true) = (selection, modifiers.ctrl() || modifiers.meta() || modifiers.shift()) {
                    selection.start_with(&started);
                }
            },
            div { class: "kind",
                Glyph { icon, size: IconSize::Small }
                "{kind}"
                span { class: "when", "{when}" }
                if matches!(item.kind, InboxKind::Categorize { .. }) {
                    RescanButton { ids: vec![item.id.clone()], is_icon: true }
                }
            }
            div { class: "head",
                span { class: "trunc", "{title}" }
                span { class: "n", "{amount(transaction.amount)}" }
            }
            match item.kind.clone() {
                InboxKind::Categorize { suggestion } => rsx! {
                    if is_transfer_choice {
                        TransferForm { transaction: transaction.clone(), is_credit: suggested && transfer().is_none(), cancel_label: "Categorize instead",
                            ondone: move |()| transfer.set(None), oncancel: move |()| transfer.set(Some(false)) }
                    } else {
                        CategorizeBody { item: item.clone(), suggestion, categories, is_compact, siblings }
                        if api.is_writer() {
                            button { class: "link", r#type: "button", onclick: move |_| transfer.set(Some(true)), "Mark as transfer" }
                        }
                    }
                },
                InboxKind::Receipt { receipt } => rsx! {
                    ReceiptBody { id: item.id.clone(), charge: transaction.amount, receipt, categories, is_compact }
                },
                InboxKind::Duplicate { other, entered_by, link } => rsx! {
                    DuplicateBody { id: item.id.clone(), transaction: transaction.clone(), other: *other, entered_by, link }
                },
            }
        }
    }
}
