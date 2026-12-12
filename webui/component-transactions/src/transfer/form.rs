use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, ErrorState, FormProblem, Select, Skeleton, options,
};
use fgbudget_webui_hook_resource::{ResourceState, use_account_directory, use_backend_resource};
use fgbudget_webui_model::{Account, BackendError, ConfirmTransfer, MergeCandidate, Transaction};
use fgbudget_webui_provider_backend::{use_api, use_write};

use super::{BoundaryCategory, rows::PeerRows};
use crate::merge::linked_toast;

#[component]
pub fn TransferForm(
    transaction: Transaction,
    is_credit: bool,
    ondone: EventHandler<()>,
    oncancel: EventHandler<()>,
    #[props(into)] cancel_label: String,
) -> Element {
    let id = transaction.id.clone();
    let form_id = format!("transfer-{}", transaction.id);
    let mut accounts = use_account_directory().resource;
    let mut candidates = use_backend_resource(move |backend| {
        let id = id.clone();
        async move { backend.transfer_candidates(&id).await }
    });
    let content = match (accounts.state(), candidates.state()) {
        (ResourceState::Ready(accounts), ResourceState::Ready(found)) => rsx! {
            Choices { transaction, accounts, candidates: found.items, is_credit, ondone, oncancel, cancel_label }
        },
        (ResourceState::Failed(error), _) | (_, ResourceState::Failed(error)) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| { accounts.restart(); candidates.restart(); } }
            button { class: "link", r#type: "button", onclick: move |_| oncancel.call(()), "{cancel_label}" }
        },
        _ => {
            rsx! { Skeleton { rows: 2 } button { class: "link", r#type: "button", onclick: move |_| oncancel.call(()), "{cancel_label}" } }
        }
    };
    rsx! { div { id: form_id, class: "transfer-choice", {content} } }
}

#[component]
fn Choices(
    transaction: Transaction,
    accounts: Vec<Account>,
    candidates: Vec<MergeCandidate>,
    is_credit: bool,
    ondone: EventHandler<()>,
    oncancel: EventHandler<()>,
    cancel_label: String,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let mut manual = use_signal(|| false);
    let mut account_id = use_signal(String::new);
    let mut peer_id = use_signal(String::new);
    let mut category_id = use_signal(String::new);
    let incoming = transaction.amount > 0;
    let is_manual = manual() || candidates.is_empty();
    let possible: Vec<_> = candidates
        .iter()
        .filter(|c| !is_manual || c.transaction.account_id == account_id())
        .cloned()
        .collect();
    let peer = possible
        .iter()
        .find(|c| c.transaction.id == peer_id())
        .map(|c| &c.transaction);
    let account = if is_manual {
        account_id()
    } else {
        peer.map(|tx| tx.account_id.clone()).unwrap_or_default()
    };
    let own = accounts.iter().find(|a| a.id == transaction.account_id);
    let other = accounts.iter().find(|a| a.id == account && !a.closed);
    let crossing = own
        .zip(other)
        .is_some_and(|(a, b)| a.on_budget != b.on_budget);
    let existing = if own.is_some_and(|a| a.on_budget) {
        transaction.category_id.as_deref()
    } else {
        peer.and_then(|p| p.category_id.as_deref())
    };
    let category = category_id();
    let category = if category.is_empty() {
        existing.unwrap_or_default().to_owned()
    } else {
        category
    };
    let input = ConfirmTransfer {
        account_id: account,
        other_id: peer.map(|tx| tx.id.clone()),
        category_id: crossing.then(|| category.clone()).filter(|c| !c.is_empty()),
    };
    let can_submit = other.is_some()
        && (possible.is_empty() || peer.is_some())
        && (!crossing || !category.is_empty());
    let account_label = if incoming { "Paid from" } else { "Paid to" };
    let account_label = if is_credit {
        account_label
    } else if incoming {
        "From account"
    } else {
        "To account"
    };
    let suffix = if is_credit { "payment" } else { "transfer" };
    let action = format!(
        "{} {suffix}",
        if peer.is_some() { "Link" } else { "Record" }
    );
    let txid = transaction.id.clone();
    let select_id = format!("transfer-account-{txid}");
    let opts = options(
        std::iter::once((String::new(), "Choose an account".to_owned())).chain(
            accounts
                .iter()
                .filter(|a| !a.closed && a.id != transaction.account_id)
                .map(|a| (a.id.clone(), a.name.clone())),
        ),
    );
    rsx! {
        if is_credit {
            div { class: "sug", fgbudget_webui_component_icons::Glyph { icon: fgbudget_webui_component_icons::Icon::Spark } span { "Suggested " b { "Credit payment" } } }
        }
        if is_manual {
            div { class: "fld", label { r#for: "{select_id}", "{account_label}" }
                Select { id: select_id.clone(), label: account_label, value: account_id(), is_bare: true, options: opts,
                    onchange: move |value| { account_id.set(value); peer_id.set(String::new()); category_id.set(String::new()); write.clear(); } }
            }
        }
        if !possible.is_empty() {
            PeerRows { rows: possible.clone(), selected: peer_id(), is_incoming: incoming,
                onpick: move |row: Transaction| { peer_id.set(row.id); category_id.set(String::new()); write.clear(); } }
        }
        if crossing {
            BoundaryCategory { id: format!("transfer-category-{txid}"), value: category,
                onchange: move |id| category_id.set(id) }
        }
        FormProblem { text: write.problem() }
        div { class: "acts",
            if is_manual || peer.is_some() {
                Button { is_disabled: !can_submit || write.is_busy(), is_busy: write.is_busy(), onclick: move |_| {
                    let (backend, id, choice) = (api.backend(), txid.clone(), input.clone());
                    let context = super::budget_key(api);
                    if context.is_none() || !api.is_writer() { return; }
                    let origin = context.clone();
                    write.submit(async move {
                        if super::budget_key(api) != origin { return Err(BackendError::Forbidden); }
                        let result = backend.confirm_transfer(&id, choice).await;
                        if matches!(&result, Err(BackendError::Conflict(_))) && super::budget_key(api) == origin { api.changed(); }
                        result
                    }, move |row| { if super::budget_key(api) == context { linked_toast(api, row.id.clone()); } String::new() }, ondone);
                }, "{action}" }
            }
            if !is_manual {
                Button { kind: ButtonKind::Quiet, onclick: move |_| { manual.set(true); peer_id.set(String::new()); category_id.set(String::new()); }, "Choose an account" }
            } else if !candidates.is_empty() {
                Button { kind: ButtonKind::Quiet, onclick: move |_| { manual.set(false); account_id.set(String::new()); peer_id.set(String::new()); category_id.set(String::new()); }, "Show matches" }
            }
            Button { kind: ButtonKind::Quiet, onclick: move |_| oncancel.call(()), "{cancel_label}" }
        }
    }
}
