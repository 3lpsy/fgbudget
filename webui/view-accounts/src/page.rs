use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, MenuItem, MoreMenu, Section, Skeleton, Stale,
    Toolbar,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Account, BankConnection};
use fgbudget_webui_money::whole;
use fgbudget_webui_provider_backend::use_api;

use crate::access::{BankAccess, bank_access};
use crate::add::AddSheet;
use crate::banks::Banks;
use crate::closed::{ClosedAccounts, others};
use crate::edit::EditSheet;
use crate::links::LinksSheet;
use crate::open::Open;
use crate::range::RangeToolSheet;
use crate::range_words::RangeTool;
use crate::reconcile::ReconcileSheet;
use crate::row::AccountRow;
use crate::status::{NET_CASH, empty_words, net_cash};
use crate::sync::{SyncButton, SyncLine};
use crate::sync_note::Asked;
use crate::token::TokenSheet;

/// `/accounts`.
#[component]
pub fn AccountsPage() -> Element {
    let api = use_api();
    let mut accounts = use_backend_resource(|backend| async move { backend.accounts().await });
    let banks = use_backend_resource(|backend| async move { backend.bank_connections().await });
    let mut open = use_signal(|| None::<Open>);
    let asked = use_signal(|| None::<Asked>);
    let sync_range = use_callback(move |()| open.set(Some(Open::Range(RangeTool::Sync))));
    let export_range = use_callback(move |()| open.set(Some(Open::Range(RangeTool::Export))));
    let stale = accounts.reload_error();
    let list = match accounts.state() {
        ResourceState::Loading => {
            return rsx! {
                Skeleton { rows: 5 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                ErrorState { message: error.to_string(), onretry: move |()| accounts.restart() }
            };
        }
        ResourceState::Ready(list) => list,
    };
    // Nothing about banks shows until their answer lands; the accounts never wait for it.
    let (is_bank_on, connections) = match banks.state() {
        ResourceState::Ready(banks) => (Some(banks.enabled), banks.connections),
        _ => (None, Vec::new()),
    };
    let access = bank_access(api.is_writer(), api.is_manager());
    let can_connect = is_bank_on == Some(true) && access == BankAccess::Manage;
    // Asking the banks for news is any writer's; changing the connections is the owner's.
    let can_sync = is_bank_on == Some(true) && api.is_writer() && !connections.is_empty();
    let is_owner_only = is_bank_on == Some(true) && access == BankAccess::OwnerOnly;
    // The banks name every account they feed, a closed one too.
    let fed: Vec<Account> = list
        .iter()
        .filter(|account| account.sync.connection_id.is_some())
        .cloned()
        .collect();
    // A range is read for one connection's open accounts, so only one that feeds any is asked.
    let ranged: Vec<Account> = fed.iter().filter(|a| !a.closed).cloned().collect();
    let is_feeding = |one: &&BankConnection| {
        ranged
            .iter()
            .any(|a| a.sync.connection_id.as_deref() == Some(one.id.as_str()))
    };
    let feeding: Vec<BankConnection> = connections.iter().filter(is_feeding).cloned().collect();
    let range_menu = vec![
        MenuItem::new("Sync range", sync_range),
        MenuItem::new("Export range", export_range),
    ];
    let (closed, list): (Vec<Account>, Vec<Account>) =
        list.into_iter().partition(|account| account.closed);
    let (on_budget, off_budget): (Vec<Account>, Vec<Account>) =
        list.iter().cloned().partition(|account| account.on_budget);
    let sum = |accounts: &[Account]| whole(accounts.iter().map(|account| account.balance).sum());
    // The banks and the closed accounts stand beside the list when there are any.
    let has_side =
        is_bank_on == Some(false) || !connections.is_empty() || is_owner_only || !closed.is_empty();
    rsx! {
        if let Some(error) = stale {
            Stale { message: error.to_string() }
        }
        div { class: if has_side { "split2" } else { "" },
          div {
            if list.is_empty() {
                EmptyState { icon: Icon::Bank, title: "No accounts yet", text: empty_words(api.is_writer(), can_connect).to_owned(),
                    if api.is_writer() {
                        div { class: "addrow",
                            Button { icon: Icon::Plus, onclick: move |_| open.set(Some(Open::Add)), "Add account" }
                            if can_connect {
                                Button { kind: ButtonKind::Quiet, icon: Icon::Bank, onclick: move |_| open.set(Some(Open::Connect)), "Connect" }
                            }
                        }
                    }
                }
            } else {
                Toolbar {
                    label: "Totals",
                    actions: rsx! {
                        if can_sync {
                            SyncButton { asked, connections: connections.clone() }
                        }
                        if api.is_writer() {
                            Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::Add)), "Add account" }
                            if can_connect {
                                Button { kind: ButtonKind::Quiet, icon: Icon::Bank, onclick: move |_| open.set(Some(Open::Connect)), "Connect" }
                                if !feeding.is_empty() {
                                    MoreMenu { label: "More for banks", items: range_menu }
                                }
                            }
                        }
                    },
                    span { class: "fig", title: NET_CASH, "aria-label": "Net cash {sum(&net_cash(&list))}. {NET_CASH}",
                        "Net cash "
                        b { class: "n", id: "net-cash", "{sum(&net_cash(&list))}" }
                    }
                }
                if can_sync {
                    SyncLine { asked, connections: connections.clone() }
                }
                if !on_budget.is_empty() {
                    Section { title: "On budget", total: sum(&on_budget),
                        for account in on_budget {
                            AccountRow { key: "{account.id}", account, open }
                        }
                    }
                }
                if !off_budget.is_empty() {
                    Section { title: "Off budget", total: sum(&off_budget),
                        for account in off_budget {
                            AccountRow { key: "{account.id}", account, open }
                        }
                    }
                }
            }
          }
          if has_side {
          div {
            Banks { connections, accounts: fed, is_off: is_bank_on == Some(false), is_owner_only, can_manage: access == BankAccess::Manage, open }
            if !closed.is_empty() {
                ClosedAccounts { accounts: closed }
            }
          }
          }
        }
        match open() {
            Some(Open::Add) => rsx! {
                AddSheet { open }
            },
            Some(Open::Edit(account)) => rsx! {
                // The form edits what it opened; what closing would move is the balance now.
                EditSheet {
                    others: others(&list, &account.id),
                    account: Account { balance: list.iter().find(|one| one.id == account.id).map_or(account.balance, |one| one.balance), ..*account },
                    open,
                }
            },
            Some(Open::Reconcile(account)) => rsx! {
                // The row as loaded now: the gap follows a sync or another member's clearing.
                ReconcileSheet { account: list.iter().find(|one| one.id == account.id).cloned().unwrap_or(*account), open }
            },
            Some(Open::Connect) => rsx! {
                TokenSheet { open }
            },
            Some(Open::Reconnect { connection_id, name }) => rsx! {
                TokenSheet { renew: (connection_id, name), open }
            },
            Some(Open::Links(connection)) => rsx! {
                LinksSheet { accounts: list.clone(), connection: *connection, open }
            },
            Some(Open::Range(tool)) => rsx! {
                RangeToolSheet { tool, connections: feeding.clone(), accounts: ranged.clone(), open }
            },
            None => rsx! {},
        }
    }
}
