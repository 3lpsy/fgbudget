use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, DateInput, Field, Options, Select};
use fgbudget_webui_model::{Account, ProviderAccount};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

use crate::groups::offered_groups;
use crate::plan::Choice;
use crate::refusal::say_refusal;
use crate::write::put;

/// What a linked bank account feeds and since when.
pub(crate) fn feeds_line(account: &ProviderAccount, accounts: &[Account]) -> String {
    let name = account
        .account_id
        .as_ref()
        .and_then(|id| accounts.iter().find(|held| held.id == *id))
        .map(|held| held.name.as_str())
        .unwrap_or("an account");
    match account.sync_start {
        Some(start) => format!("Feeds {name} from {}", start.short()),
        None => format!("Feeds {name}"),
    }
}

/// The bank's accounts under the institution each belongs to, every one either linked or
/// waiting for its choice. A row keeps its place in the bank's list, whatever its group.
#[component]
pub(crate) fn OfferedList(
    connection_id: String,
    accounts: Vec<Account>,
    options: Options,
    offered: Signal<Vec<ProviderAccount>>,
    choices: Signal<Vec<Choice>>,
    refusal: Signal<Option<(String, bool)>>,
) -> Element {
    let groups = offered_groups(&offered());
    rsx! {
        div { class: "pick",
            for group in groups {
                div { key: "{group.key}", class: "bkg",
                    if let Some(heading) = group.heading.clone() {
                        h3 { class: "bki", "{heading}" }
                    }
                    for (index, account) in group.rows.clone() {
                        if account.account_id.is_some() {
                            LinkedRow { key: "{account.external_id}", connection_id: connection_id.clone(), index, account, accounts: accounts.clone(), offered, refusal }
                        } else {
                            OfferedRow { key: "{account.external_id}", index, account, options: options.clone(), choices }
                        }
                    }
                }
            }
        }
    }
}

/// A bank account that feeds a budget account, with the way to stop it.
#[component]
pub(crate) fn LinkedRow(
    connection_id: String,
    index: usize,
    account: ProviderAccount,
    accounts: Vec<Account>,
    offered: Signal<Vec<ProviderAccount>>,
    refusal: Signal<Option<(String, bool)>>,
) -> Element {
    let api = use_api();
    let mut offered = offered;
    let mut is_busy = use_signal(|| false);
    let (external_id, name) = (account.external_id.clone(), account.name.clone());
    let unlink = move |_| {
        let (backend, connection_id) = (api.backend(), connection_id.clone());
        let (external_id, name) = (external_id.clone(), name.clone());
        is_busy.set(true);
        spawn_forever(async move {
            let answer = backend
                .unlink_bank_account(&connection_id, &external_id)
                .await;
            put(is_busy, false);
            match answer {
                Ok(()) => {
                    // The list is kept in step here: asking the bridge again costs a request.
                    if let Ok(mut rows) = offered.try_write()
                        && let Some(row) = rows.get_mut(index)
                    {
                        row.account_id = None;
                        row.sync_start = None;
                    }
                    api.changed();
                    api.toast(format!("Unlinked {name}"));
                }
                Err(error) => say_refusal(api, refusal, &error),
            }
        });
    };
    rsx! {
        div { class: "rw",
            span { class: "p trunc", "{account.name}" }
            span { class: "r",
                Button { kind: ButtonKind::Quiet, is_busy: is_busy(), label: "Unlink {account.name}", onclick: unlink, "Unlink" }
            }
            span { class: "c trunc", "{feeds_line(&account, &accounts)}" }
        }
    }
}

/// A bank account nothing is linked to: what it should feed, and from which day.
#[component]
pub(crate) fn OfferedRow(
    index: usize,
    account: ProviderAccount,
    options: Options,
    choices: Signal<Vec<Choice>>,
) -> Element {
    let mut choices = choices;
    let choice = choices().get(index).cloned().unwrap_or_default();
    let label = match account.balance {
        Some(balance) => format!("{}, {}", account.name, amount(balance)),
        None => account.name.clone(),
    };
    rsx! {
        Field { label, for_id: "link-{index}",
            Select {
                id: "link-{index}",
                label: "What {account.name} feeds",
                options,
                value: choice.target.clone(),
                onchange: move |target: String| {
                    if let Some(slot) = choices.write().get_mut(index) {
                        slot.target = target;
                    }
                },
            }
        }
        if !choice.target.is_empty() {
            Field { label: "Import from (optional)", for_id: "link-start-{index}",
                DateInput {
                    id: "link-start-{index}",
                    value: choice.start.clone(),
                    oninput: move |start: String| {
                        if let Some(slot) = choices.write().get_mut(index) {
                            slot.start = start;
                        }
                    },
                }
            }
        }
    }
}
