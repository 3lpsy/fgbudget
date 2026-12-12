use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, OffNote, Section};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Account, BankConnection, Role};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;

use crate::access::owner_only_words;
use crate::groups::bank_groups;
use crate::open::Open;
use crate::requests::requests_line;
use crate::status::{BANKS_OFF, CONNECTION, bank_balance_words, bank_line, link_words};

/// The bank connections and how each is doing, or the quiet line that says this server links
/// none. "Manage" leads to a connection's accounts, for the owner or an admin; anyone else
/// sees the state alone, and a writer among them one line that says who manages. `accounts`
/// are the budget's accounts a bank feeds.
#[component]
pub(crate) fn Banks(
    connections: Vec<BankConnection>,
    accounts: Vec<Account>,
    is_off: bool,
    is_owner_only: bool,
    can_manage: bool,
    open: Signal<Option<Open>>,
) -> Element {
    let can_sync = !connections.is_empty();
    rsx! {
        if is_off {
            OffNote { id: "banks-off", title: "Bank sync is off.", text: BANKS_OFF }
        } else if !connections.is_empty() {
            Section { title: "Banks",
                for connection in connections {
                    ConnectionBlock { key: "{connection.id}", connection, accounts: accounts.clone(), can_manage, open }
                }
            }
        }
        if is_owner_only {
            OwnerOnly { can_sync }
        }
    }
}

/// One connection as what it is: the link to the bridge with its state and its day of
/// requests, then the accounts it feeds under the institution each belongs to.
#[component]
fn ConnectionBlock(
    connection: BankConnection,
    accounts: Vec<Account>,
    can_manage: bool,
    open: Signal<Option<Open>>,
) -> Element {
    let api = use_api();
    let mut open = open;
    let now = api.clock().now;
    let (line, is_bad) = bank_line(&connection, now);
    let requests = requests_line(&connection, now);
    let groups = bank_groups(&connection, &accounts);
    let held = connection.clone();
    rsx! {
        div { class: "bk",
            div { class: "rw",
                span { class: "p trunc", "{CONNECTION}" }
                span { class: "r",
                    if can_manage {
                        Button {
                            kind: ButtonKind::Quiet,
                            label: "Manage {connection.institution}",
                            onclick: move |_| open.set(Some(Open::Links(Box::new(held.clone())))),
                            "Manage"
                        }
                    }
                }
                span { class: if is_bad { "c warn" } else { "c" }, "{line}" }
                if let Some((words, is_low)) = requests {
                    span { class: if is_low { "c warn bkq" } else { "c bkq" }, "{words}" }
                }
            }
            for group in groups {
                div { key: "{group.key}", class: "bkg",
                    if let Some(title) = group.title.clone() {
                        h3 { class: "bki", "{title}" }
                    }
                    for account in group.accounts.clone() {
                        LinkedAccount { key: "{account.id}", account }
                    }
                }
            }
        }
    }
}

/// One account a connection feeds: its name, how its link stands and, when the last sync
/// read it, the bank's own balance with its age. Both lines stay whatever is known, so no
/// answer moves it and a failed sync blanks nothing.
#[component]
fn LinkedAccount(account: Account) -> Element {
    let api = use_api();
    let (words, is_bad) = link_words(account.sync.state);
    let aged = bank_balance_words(account.sync.bank_balance_at, api.clock().now);
    let balance = account.sync.bank_balance.map(amount);
    rsx! {
        div { class: "bka",
            span { class: "p trunc", "{account.name}" }
            span { class: "n bkb",
                if let Some(balance) = balance.clone() {
                    "{balance}"
                }
            }
            // The space keeps the two captions apart where the row is read or copied as text.
            span { class: if is_bad { "c warn" } else { "c" }, "{words} " }
            span { class: "c bkb",
                if balance.is_some() {
                    "{aged}"
                }
            }
        }
    }
}

/// Who manages the banks, for a writer who does not. The people are asked for only here.
#[component]
fn OwnerOnly(can_sync: bool) -> Element {
    let members = use_backend_resource(|backend| async move { backend.members().await });
    let owner = match members.state() {
        ResourceState::Ready(members) => members
            .into_iter()
            .find(|member| member.role == Role::Owner && !member.is_you)
            .map(|member| member.display_name),
        _ => None,
    };
    rsx! {
        p { class: "body hint", id: "banks-owner-only", "{owner_only_words(owner.as_deref(), can_sync)}" }
    }
}
