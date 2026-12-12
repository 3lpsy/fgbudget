use dioxus::prelude::*;
use fgbudget_webui_component_kit::{AmountInput, Button, Field, Sheet};
use fgbudget_webui_model::{Account, ReconcileInput};
use fgbudget_webui_money::{amount, parse, plain, signed};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::open::Open;
use crate::refusal::account_refusal;
use crate::status::difference;

/// What the toast says a reconciliation did.
pub(crate) fn reconciled_words(count: u32, adjustment: i64) -> String {
    match (adjustment, count) {
        (0, 1) => "Reconciled 1 transaction".to_owned(),
        (0, count) => format!("Reconciled {count} transactions"),
        (adjustment, _) => format!("Reconciled, adjusted by {}", signed(adjustment)),
    }
}

/// Reconcile an account against a statement: type what the statement says, see what differs,
/// and lock every cleared transaction.
#[component]
pub(crate) fn ReconcileSheet(account: Account, open: Signal<Option<Open>>) -> Element {
    let api = use_api();
    let mut open = open;
    let write = use_write();
    let close = use_callback(move |()| open.set(None));
    let mut text = use_signal(|| plain(account.cleared_balance));
    let parsed = parse(&text()).ok();
    let gap = parsed.map(|statement| difference(&account, statement));
    let id = account.id.clone();
    let submit = use_callback(move |()| match parse(&text.peek()) {
        Err(error) => write.refuse(error.message()),
        Ok(statement_balance) => {
            let (backend, id) = (api.backend(), id.clone());
            write.submit(
                async move {
                    backend
                        .reconcile_account(&id, ReconcileInput { statement_balance })
                        .await
                        .map_err(account_refusal)
                },
                |done| reconciled_words(done.reconciled_count, done.adjustment),
                close,
            );
        }
    });
    rsx! {
        Sheet { title: "Reconcile {account.name}", onclose: move |()| open.set(None),
            div { class: "lines",
                div { class: "ln",
                    span { "Cleared here" }
                    span {}
                    span { class: "n", "{amount(account.cleared_balance)}" }
                }
                if account.uncleared_count > 0 {
                    div { class: "ln",
                        span { class: "dim", "Not cleared yet" }
                        span {}
                        span { class: "n dim", "{account.uncleared_count}" }
                    }
                }
            }
            Field { label: "Statement balance", for_id: "statement-balance", message: write.problem(),
                AmountInput {
                    id: "statement-balance",
                    value: text(),
                    label: "Statement balance",
                    is_signed: true,
                    is_invalid: !write.problem().is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        write.clear();
                        text.set(typed);
                    },
                    oncommit: move |()| submit.call(()),
                }
            }
            p { class: "hint", role: "status", id: "reconcile-gap",
                match gap {
                    Some(0) => "Matches. Cleared transactions will be locked.".to_owned(),
                    Some(gap) => format!("Off by {}. An adjustment of that size will be added.", amount(gap.abs())),
                    None => "Enter what the statement says.".to_owned(),
                }
            }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| submit.call(()), "Reconcile" }
            }
        }
    }
}
