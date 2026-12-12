use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, OffNote, Section, SectionError, SectionWaiting, Tag, Tone,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::config::{ConfigSection, Group};
use crate::words::connection_line;

/// The bank links and how each is doing. Mending one happens on Accounts.
#[component]
pub(crate) fn Banks() -> Element {
    let api = use_api();
    let now = api.clock().now;
    let can_manage = api.is_writer() && api.is_manager();
    let mut connections =
        use_backend_resource(|backend| async move { backend.bank_connections().await });
    let banks = match connections.state() {
        ResourceState::Ready(banks) => banks,
        ResourceState::Loading => {
            return rsx! {
                SectionWaiting { title: "Bank connections", rows: 1 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                SectionError { title: "Bank connections", error: error.to_string(), onretry: move |()| connections.restart() }
            };
        }
    };
    rsx! {
        ConfigSection { title: "Bank connections", group: Group::Banks, action: rsx! {
            if banks.enabled && !banks.connections.is_empty() {
                Link { class: "link", to: path::ACCOUNTS, "Accounts" }
            }
        },
            if !banks.enabled {
                OffNote { id: "banks-off", title: "Bank sync is off.", text: "Turned on, it brings in your bank's transactions by itself." }
            } else if banks.connections.is_empty() {
                p { class: "body dim",
                    "No bank is connected."
                    if can_manage {
                        " "
                        Link { class: "link", to: path::ACCOUNTS, "Connect one on Accounts" }
                    }
                }
            }
            for connection in banks.connections {
                div { key: "{connection.id}", class: "rw",
                    span { class: "p trunc", "{connection.institution}" }
                    span { class: "r",
                        if can_manage && connection_line(&connection, now).1 {
                            Link { class: "link go", to: path::ACCOUNTS, "Reconnect" }
                        }
                    }
                    span { class: if connection_line(&connection, now).1 { "c warn" } else { "c" }, "{connection_line(&connection, now).0}" }
                }
            }
        }
    }
}

/// Who shares the budget and as what.
#[component]
pub(crate) fn People() -> Element {
    let mut members = use_backend_resource(|backend| async move { backend.members().await });
    let members = match members.state() {
        ResourceState::Ready(members) => members,
        ResourceState::Loading => {
            return rsx! {
                SectionWaiting { title: "People" }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                SectionError { title: "People", error: error.to_string(), onretry: move |()| members.restart() }
            };
        }
    };
    rsx! {
        Section { title: "People", total: members.len().to_string(),
            for member in members {
                div { key: "{member.user_id}", class: "rw one",
                    span { class: "p trunc",
                        "{member.display_name}"
                        if member.is_you {
                            span { class: "faint", " (you)" }
                        }
                    }
                    span { class: "r",
                        Tag { tone: if member.role == fgbudget_webui_model::Role::Owner { Tone::Accent } else { Tone::Plain }, "{member.role.label()}" }
                    }
                }
            }
            p { class: "body dim", "Only people with access to this budget are listed here." }
        }
    }
}

/// Where an admin reads what proposals and changes to recurring items did to the budget.
#[component]
pub(crate) fn Activity() -> Element {
    rsx! {
        Section { title: "Activity",
            div { class: "rw one", id: "activity-link",
                span { class: "p", "Budget activity, including proposals, recurring items and tool calls" }
                span { class: "r",
                    Link { class: "link", to: path::ACTIVITY, "Open" }
                }
            }
        }
    }
}

/// The version, and the way out.
#[component]
pub(crate) fn About() -> Element {
    let api = use_api();
    let about = use_backend_resource(|backend| async move { backend.about().await });
    let version = match about.state() {
        ResourceState::Ready(about) => about.version,
        _ => String::new(),
    };
    rsx! {
        Section { title: "About",
            div { class: "rw one",
                span { class: "p", "fgbudget" }
                span { class: "r n", id: "version", "{version}" }
            }
            div { class: "rw one",
                span { class: "p", "Session" }
                span { class: "r",
                    Button { kind: ButtonKind::Quiet, icon: Icon::SignOut, onclick: move |_| api.sign_out(), "Sign out" }
                }
            }
        }
    }
}
