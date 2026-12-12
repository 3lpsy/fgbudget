use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Section};
use fgbudget_webui_model::{Id, MailCandidate};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

/// One transaction the message could be about, with the button that ties them.
#[component]
fn CandidateRow(candidate: MailCandidate, can_write: bool, onassign: EventHandler<Id>) -> Element {
    let payee = candidate
        .payee
        .clone()
        .unwrap_or_else(|| "No payee".to_owned());
    let mut said = candidate.date.short();
    if let Some(account) = &candidate.account {
        said = format!("{said} · {account}");
    }
    let figure = amount(candidate.amount);
    let id = candidate.transaction_id;
    rsx! {
        div { class: "rw mcand",
            span { class: "p trunc", "{payee}" }
            span { class: "r",
                "{figure}"
                if can_write {
                    Button { kind: ButtonKind::Quiet, onclick: move |_| onassign.call(id.clone()), "Assign" }
                }
            }
            span { class: "c trunc", "{said}" }
        }
    }
}

/// The transactions a message could be about, best first. Assign ties it to one; the rest
/// stay as they are.
#[component]
pub(crate) fn Candidates(id: Id, candidates: Vec<MailCandidate>) -> Element {
    let api = use_api();
    let assign = use_callback(move |transaction_id: Id| {
        let (backend, id) = (api.backend(), id.clone());
        api.run(
            async move { backend.assign_mail(&id, &transaction_id).await },
            move |_| api.toast("Matched"),
        );
    });
    rsx! {
        Section { title: "Could be", total: "{candidates.len()}",
            div { id: "mail-candidates",
                for candidate in candidates {
                    CandidateRow {
                        key: "{candidate.transaction_id}",
                        candidate: candidate.clone(),
                        can_write: api.is_writer(),
                        onassign: assign,
                    }
                }
            }
        }
    }
}
