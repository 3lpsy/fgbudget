use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Brand, Glyph};
use fgbudget_webui_component_kit::{Tag, Tone};
use fgbudget_webui_model::{Account, Member};
use fgbudget_webui_money::{amount, whole};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::{Offered, Place, path};

use crate::entries::icon;
use crate::status::{Avatars, SyncIndicator};
use fgbudget_webui_component_budgets::BudgetSwitcher;

/// One account in the sidebar: a mark for its link's health, its name and its balance.
#[component]
fn AccountLine(account: Account) -> Element {
    let mark = if account.is_reconnect_needed() {
        "bad"
    } else if account.on_budget {
        ""
    } else {
        "off"
    };
    rsx! {
        Link { class: "sa", to: path::account(&account.id),
            i { class: mark, "aria-hidden": "true" }
            span { class: "trunc",
                "{account.name}"
                if account.is_reconnect_needed() {
                    Tag { tone: Tone::Warn, "Reconnect" }
                }
            }
            span { class: if account.balance < 0 { "n neg" } else { "n" }, "{amount(account.balance)}" }
        }
    }
}

#[component]
fn AccountGroup(title: String, accounts: Vec<Account>) -> Element {
    let total: i64 = accounts.iter().map(|account| account.balance).sum();
    rsx! {
        if !accounts.is_empty() {
            div {
                h3 {
                    span { "{title}" }
                    span { class: "n", "{whole(total)}" }
                }
                for account in accounts {
                    AccountLine { key: "{account.id}", account }
                }
            }
        }
    }
}

/// The desktop sidebar: every place, the accounts with their balances, sync and people.
/// `offered` says which optional places the server has on.
#[component]
pub(crate) fn Sidebar(
    place: Place,
    inbox_count: u32,
    unread: u64,
    offered: Offered,
    accounts: Vec<Account>,
    members: Vec<Member>,
) -> Element {
    let (on_budget, off_budget): (Vec<Account>, Vec<Account>) = accounts
        .iter()
        .filter(|account| !account.closed)
        .cloned()
        .partition(|account| account.on_budget);
    let admin = use_api().is_admin().then_some(Place::ADMIN);
    let entries: Vec<Place> = Place::SIDEBAR
        .into_iter()
        .filter(|entry| entry.is_listed(offered))
        .chain(admin.into_iter().flatten())
        .collect();
    rsx! {
        aside { class: "side",
            Brand {}
            BudgetSwitcher {}
            nav { class: "nav", "aria-label": "Main",
                for entry in entries {
                    Link { key: "{entry.label()}", to: entry.path(), "aria-current": if entry == place { "page" } else { "false" },
                        Glyph { icon: icon(entry) }
                        "{entry.label()}"
                        if entry == Place::Inbox && inbox_count > 0 {
                            em {
                                "{inbox_count}"
                                span { class: "vh", " to review" }
                            }
                        }
                        if entry == Place::Notifications && unread > 0 {
                            em {
                                "{unread}"
                                span { class: "vh", " unread" }
                            }
                        }
                    }
                }
            }
            AccountGroup { title: "On budget", accounts: on_budget }
            AccountGroup { title: "Off budget", accounts: off_budget }
            div { class: "foot",
                SyncIndicator { accounts }
                span { class: "sp" }
                Avatars { members }
            }
        }
    }
}
