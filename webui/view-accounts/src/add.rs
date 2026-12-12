use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    AmountInput, Button, Field, Select, Sheet, TextInput, Toggle, options,
};
use fgbudget_webui_model::{AccountInput, AccountKind};
use fgbudget_webui_money::parse;
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::open::Open;
use crate::refusal::{NAME_TAKEN, account_refusal};

fn kind_key(kind: AccountKind) -> String {
    kind.label().to_owned()
}

/// A new account kept by hand: a name, a kind, whether the budget counts it, and what it
/// holds today. It stays open until the server has it, so a refusal keeps what was typed.
#[component]
pub(crate) fn AddSheet(open: Signal<Option<Open>>) -> Element {
    let api = use_api();
    let mut open = open;
    let write = use_write().on_conflict(NAME_TAKEN);
    let close = use_callback(move |()| open.set(None));
    let mut name = use_signal(String::new);
    let mut kind = use_signal(|| AccountKind::Checking);
    let mut on_budget = use_signal(|| true);
    let mut balance = use_signal(String::new);
    let create = use_callback(move |()| {
        let typed = name.peek().trim().to_owned();
        if typed.is_empty() {
            return write.refuse("Give the account a name");
        }
        let starting_balance = match balance.peek().trim() {
            "" => 0,
            text => match parse(text) {
                Ok(amount) => amount,
                Err(error) => return write.refuse(error.message()),
            },
        };
        let input = AccountInput {
            name: typed.clone(),
            kind: *kind.peek(),
            on_budget: *on_budget.peek(),
            starting_balance,
        };
        let backend = api.backend();
        write.submit(
            async move { backend.create_account(input).await.map_err(account_refusal) },
            move |_| format!("Added {typed}"),
            close,
        );
    });
    rsx! {
        Sheet { title: "Add account", onclose: move |()| open.set(None),
            Field { label: "Name", for_id: "account-name", message: write.problem(),
                TextInput {
                    id: "account-name",
                    value: name(),
                    placeholder: "Such as Checking",
                    is_invalid: !write.problem().is_empty() && name().trim().is_empty(),
                    is_focused: true,
                    oninput: move |typed| {
                        write.clear();
                        name.set(typed);
                    },
                }
            }
            Field { label: "Kind", for_id: "account-kind",
                Select {
                    id: "account-kind",
                    label: "Kind",
                    options: options(AccountKind::ALL.map(|kind| (kind_key(kind), kind.label()))),
                    value: kind_key(kind()),
                    onchange: move |key: String| {
                        if let Some(chosen) = AccountKind::ALL.into_iter().find(|kind| kind_key(*kind) == key) {
                            kind.set(chosen);
                            // Investments and loans are not money to budget with.
                            on_budget.set(!matches!(chosen, AccountKind::Investment | AccountKind::Loan));
                        }
                    },
                }
            }
            Field { label: "Balance today", for_id: "account-balance",
                AmountInput { id: "account-balance", value: balance(), label: "Balance today", is_signed: true, oninput: move |typed| balance.set(typed), oncommit: move |()| create.call(()) }
            }
            div { class: "fld",
                span { class: "lab", "On budget" }
                span { class: "dim", if on_budget() { "Its money can be budgeted" } else { "Tracked only" } }
                Toggle { label: "On budget", is_on: on_budget(), onchange: move |is_on| on_budget.set(is_on) }
            }
            div { class: "foot",
                Button { is_busy: write.is_busy(), onclick: move |_| create.call(()), "Add account" }
            }
        }
    }
}
