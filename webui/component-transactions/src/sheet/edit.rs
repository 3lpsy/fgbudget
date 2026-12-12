use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_component_mail::TransactionMail;
use fgbudget_webui_component_recurring::TransactionRecurring;
use fgbudget_webui_model::{Account, Transaction};
use fgbudget_webui_provider_backend::{Write, use_api};

use crate::merge::MergeActions;

/// What only an edit offers below the form: the transfer's other side or marking one, ignore,
/// merge, its recurring item and mail, and delete. `is_edited`: the form differs from the row.
#[component]
pub(super) fn EditActions(
    transaction: Transaction,
    accounts: Vec<Account>,
    is_edited: bool,
    write: Write,
    onmark: EventHandler<()>,
    onsavemerge: EventHandler<()>,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let mut is_confirming = use_signal(|| false);
    let id = transaction.id.clone();
    let delete = move |_| {
        let (backend, id) = (api.backend(), id.clone());
        write.submit(
            async move { backend.delete_transaction(&id).await },
            |()| "Transaction deleted".to_owned(),
            onclose,
        );
    };
    rsx! {
        if let Some(peer_id) = &transaction.transfer_transaction_id {
            p { class: "hint", if transaction.is_credit_payment(&accounts) { "Credit payment. " } "{transaction.payee_name}" }
            crate::transfer::OtherSide { peer_id: peer_id.clone() }
        } else if !transaction.is_split() && !transaction.reconciled && !transaction.is_transfer() {
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, icon: Icon::Swap, is_disabled: is_edited,
                    onclick: move |_| onmark.call(()), "Mark as transfer" }
            }
            if is_edited {
                p { class: "hint", "Save your edits before marking this as a transfer." }
            }
        }
        if !transaction.reconciled && api.is_writer() {
            crate::ignore::IgnoreAction { transaction: transaction.clone(), is_edited, onclose }
        }
        MergeActions { transaction: transaction.clone(), is_edited, onsave: onsavemerge, onclose }
        TransactionRecurring { transaction: transaction.clone(), ondone: onclose }
        TransactionMail { transaction: transaction.clone() }
        if is_confirming() {
            p { class: "hint", "A deleted transaction cannot be brought back." }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, onclick: move |_| is_confirming.set(false), "Keep" }
                Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), onclick: delete, "Delete for good" }
            }
        } else {
            div { class: "apart",
                Button { kind: ButtonKind::Remove, icon: Icon::Trash, onclick: move |_| is_confirming.set(true), "Delete transaction" }
            }
        }
    }
}
