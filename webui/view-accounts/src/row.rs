use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_model::Account;
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::open::Open;
use crate::status::{NOT_LINKED, fed_by, icon, status_parts};

/// One account: its name leads to its transactions, its action reconciles or reconnects.
#[component]
pub(crate) fn AccountRow(account: Account, open: Signal<Option<Open>>) -> Element {
    let api = use_api();
    let mut open = open;
    let clock = api.clock();
    let (status, gap, is_bad) = status_parts(&account, clock.now, clock.today);
    let bank = fed_by(&account);
    // "Not linked" already says the balance is kept by hand.
    let status = match &bank {
        Some(_) => status,
        None => status
            .strip_prefix("Manual, ")
            .map(str::to_owned)
            .unwrap_or(status),
    };
    let (held, edited) = (account.clone(), account.clone());
    rsx! {
        div { class: "ac",
            Glyph { icon: icon(account.kind) }
            Link { class: "nm trunc", to: path::account(&account.id), "{account.name}" }
            span { class: if account.balance < 0 { "n bal neg" } else { "n bal" }, "{amount(account.balance)}" }
            span { class: if is_bad { "st bad" } else { "st" },
                if is_bad {
                    Glyph { icon: Icon::Alert, size: IconSize::Small }
                } else {
                    i { class: "dot", "aria-hidden": "true" }
                }
                span {
                    span { class: if bank.is_some() { "bank" } else { "bank off" }, title: "The bank that feeds this account",
                        "{bank.as_deref().unwrap_or(NOT_LINKED)}"
                    }
                    ", {status}"
                    if let Some(gap) = gap {
                        ", "
                        span { class: "gap", "{gap}" }
                    }
                }
            }
            span { class: "do",
                if api.is_writer() {
                    button {
                        class: "act",
                        r#type: "button",
                        "aria-label": "Edit {account.name}",
                        onclick: move |_| open.set(Some(Open::Edit(Box::new(edited.clone())))),
                        "Edit"
                    }
                    if let (true, Some(connection_id)) = (api.is_manager() && account.is_reconnect_needed(), account.sync.connection_id.clone()) {
                        button {
                            class: "act go",
                            r#type: "button",
                            "aria-label": "Reconnect {account.name}",
                            onclick: move |_| open.set(Some(Open::Reconnect { connection_id: connection_id.clone(), name: held.name.clone() })),
                            "Reconnect"
                        }
                    } else {
                        button {
                            class: "act",
                            r#type: "button",
                            "aria-label": "Reconcile {account.name}",
                            onclick: {
                                let held = account.clone();
                                move |_| open.set(Some(Open::Reconcile(Box::new(held.clone()))))
                            },
                            "Reconcile"
                        }
                    }
                }
            }
        }
    }
}
