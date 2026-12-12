use dioxus::prelude::*;
use fgbudget_webui_model::{MergeCandidate, Transaction};
use fgbudget_webui_money::signed;
use fgbudget_webui_provider_backend::use_api;

#[component]
pub(super) fn PeerRows(
    rows: Vec<MergeCandidate>,
    selected: String,
    is_incoming: bool,
    onpick: EventHandler<Transaction>,
) -> Element {
    let today = use_api().clock().today;
    rsx! {
        p { class: "hint", if is_incoming { "Which withdrawal is the other side?" } else { "Which deposit is the other side?" } }
        div { class: "pick", role: "group", "aria-label": "Matching transactions",
            for candidate in rows {
                button { key: "{candidate.transaction.id}", class: "rw", r#type: "button",
                    "aria-pressed": "{candidate.transaction.id == selected}",
                    onclick: { let tx = candidate.transaction.clone(); move |_| onpick.call(tx.clone()) },
                    span { class: "p trunc", "{candidate.transaction.account_name}" }
                    span { class: "r", span { class: "n", "{signed(candidate.transaction.amount)}" } }
                    span { class: "c", "{candidate.transaction.date.label(today)}, {candidate.transaction.payee_name}" }
                }
            }
        }
    }
}
