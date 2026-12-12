use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Field, Options, Select, Sheet, TextInput, Toggle, options,
};
use fgbudget_webui_model::{Account, AccountKind, AccountPatch, CloseAccountInput};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::apart::Apart;
use crate::open::Open;
use crate::refusal::{NAME_TAKEN, STILL_HOLDS, account_refusal};

/// What changed between the account and the form, or `None` when nothing did.
pub(crate) fn patch(
    account: &Account,
    name: &str,
    kind: AccountKind,
    on_budget: bool,
) -> Option<AccountPatch> {
    let name = name.trim();
    let patch = AccountPatch {
        name: (!name.is_empty() && name != account.name).then(|| name.to_owned()),
        kind: (kind != account.kind).then_some(kind),
        on_budget: (on_budget != account.on_budget).then_some(on_budget),
    };
    (patch != AccountPatch::default()).then_some(patch)
}

/// What closing does, said before it is done.
pub(crate) fn closing_words(balance: i64, has_others: bool) -> String {
    if balance != 0 && !has_others {
        format!(
            "It still holds {} and there is no other open account to move it to.",
            amount(balance)
        )
    } else {
        "A closed account keeps its transactions and leaves the lists. You can reopen it any time."
            .to_owned()
    }
}

/// One account: rename it, change its kind or whether the budget counts it. Closing it is
/// apart from saving, and asks first. `others` are the open accounts that may take what it
/// still holds.
#[component]
pub(crate) fn EditSheet(account: Account, others: Options, open: Signal<Option<Open>>) -> Element {
    let api = use_api();
    let mut open = open;
    let write = use_write();
    let done = use_callback(move |()| open.set(None));
    let mut name = use_signal(|| account.name.clone());
    let mut kind = use_signal(|| account.kind);
    let mut on_budget = use_signal(|| account.on_budget);
    let mut is_closing = use_signal(|| false);
    let mut transfer = use_signal(|| others.first().map(|(id, _)| id.clone()).unwrap_or_default());
    let (held, id, balance) = (account.clone(), account.id.clone(), account.balance);
    let close_id = id.clone();
    let save = use_callback(move |()| {
        let Some(patch) = patch(&held, &name.peek(), *kind.peek(), *on_budget.peek()) else {
            return open.set(None);
        };
        let (backend, id) = (api.backend(), id.clone());
        write.on_conflict(NAME_TAKEN).submit(
            async move {
                backend
                    .update_account(&id, patch)
                    .await
                    .map_err(account_refusal)
            },
            |()| "Saved".to_owned(),
            done,
        );
    });
    let said = format!("Closed {}", account.name);
    let close = move |_| {
        let (backend, id, said) = (api.backend(), close_id.clone(), said.clone());
        let input = CloseAccountInput {
            transfer_account_id: Some(transfer.peek().clone())
                .filter(|other| balance != 0 && !other.is_empty()),
        };
        write.on_conflict(STILL_HOLDS).submit(
            async move {
                backend
                    .close_account(&id, input)
                    .await
                    .map_err(account_refusal)
            },
            move |()| said,
            done,
        );
    };
    let kinds = options(AccountKind::ALL.map(|kind| (kind.label(), kind.label())));
    let is_stuck = balance != 0 && others.is_empty();
    rsx! {
        Sheet { title: account.name.clone(), onclose: move |()| open.set(None),
            if is_closing() {
                p { class: "ask", id: "close-question", "Close {account.name}?" }
                if balance != 0 && !others.is_empty() {
                    Field { label: "Move its {amount(balance)} to", for_id: "close-transfer",
                        Select {
                            id: "close-transfer",
                            label: "Move its balance to",
                            options: others.clone(),
                            value: transfer(),
                            onchange: move |chosen| transfer.set(chosen),
                        }
                    }
                }
                p { class: "hint", "{closing_words(balance, !others.is_empty())}" }
                if !write.problem().is_empty() {
                    p { class: "hint warn", id: "close-problem", role: "alert", "{write.problem()}" }
                }
                div { class: "foot",
                    Button {
                        kind: ButtonKind::Quiet,
                        is_disabled: write.is_busy(),
                        onclick: move |_| {
                            write.clear();
                            is_closing.set(false);
                        },
                        "Keep open"
                    }
                    Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), is_disabled: is_stuck, onclick: close, "Close account" }
                }
            } else {
                Field { label: "Name", for_id: "edit-account-name", message: write.problem(),
                    TextInput {
                        id: "edit-account-name",
                        value: name(),
                        is_invalid: !write.problem().is_empty(),
                        oninput: move |typed| {
                            write.clear();
                            name.set(typed);
                        },
                        onenter: move |()| save.call(()),
                    }
                }
                Field { label: "Kind", for_id: "edit-account-kind",
                    Select {
                        id: "edit-account-kind",
                        label: "Kind",
                        options: kinds,
                        value: kind().label(),
                        onchange: move |key: String| {
                            if let Some(chosen) = AccountKind::ALL.into_iter().find(|kind| kind.label() == key) {
                                kind.set(chosen);
                            }
                        },
                    }
                }
                div { class: "fld",
                    span { class: "lab", "On budget" }
                    span { class: "dim", if on_budget() { "Its money can be budgeted" } else { "Tracked only" } }
                    Toggle { label: "On budget", is_on: on_budget(), onchange: move |is_on| on_budget.set(is_on) }
                }
                div { class: "foot",
                    Button { is_busy: write.is_busy(), onclick: move |_| save.call(()), "Save" }
                }
                Apart {
                    label: "Close this account…",
                    onclick: move |()| {
                        write.clear();
                        is_closing.set(true);
                    },
                }
            }
        }
    }
}
