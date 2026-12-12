use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem};
use fgbudget_webui_model::Transaction;
use fgbudget_webui_provider_backend::{SessionState, use_api, use_write};

#[component]
pub(crate) fn IgnoreAction(
    transaction: Transaction,
    is_edited: bool,
    onclose: EventHandler<()>,
) -> Element {
    let api = use_api();
    let write = use_write();
    let mut confirm = use_signal(|| false);
    let origin = use_signal(move || match api.session() {
        SessionState::SignedIn(session) => session.budget.map(|b| b.id),
        _ => None,
    });
    let id = transaction.id;
    let Some(budget) = origin() else {
        return rsx! {};
    };
    let submit = move |_| {
        let (backend, id, budget) = (api.backend(), id.clone(), budget.clone());
        write.submit(
            async move { backend.ignore_transaction(&budget, &id).await },
            |()| "Transaction ignored".into(),
            onclose,
        );
    };
    rsx! {
        if confirm() {
            p { class: "hint", "Exclude this transaction from balances, reports and the Inbox?"
                if !transaction.splits.is_empty() {
                    " Its split parts and any linked transfers will be excluded together."
                } else if transaction.transfer_account_id.is_some() {
                    " Both sides of the transfer will be excluded together."
                }
                " You can restore it from Ignored transactions."
            }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, is_disabled: write.is_busy(), onclick: move |_| confirm.set(false), "Keep transaction" }
                Button { kind: ButtonKind::Danger, is_disabled: is_edited, is_busy: write.is_busy(), onclick: submit, "Confirm ignore" }
            }
            FormProblem { text: write.problem() }
        } else {
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, is_disabled: is_edited, onclick: move |_| confirm.set(true), "Ignore transaction" }
            }
        }
    }
}
