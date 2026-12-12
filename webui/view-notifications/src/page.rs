use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, EmptyState, ErrorState, Stale};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_provider_backend::{SessionState, use_api};

use crate::bar::{Bar, UNREAD_ONLY};
use crate::group::{Entry, Shown, grouped};
use crate::group_view::EntryView;
use crate::words::budget_label;

/// How many notices one step of the list shows.
const STEP: u32 = 50;

/// Blocks standing in for the list while it loads, in the shape of a notice.
#[component]
fn NoticeSkeleton() -> Element {
    rsx! {
        div { class: "skel nskel", role: "status", "aria-label": "Loading",
            for index in 0..4 {
                div { key: "{index}", class: "nitem",
                    span { class: "ndot" }
                    span { class: "a" }
                    span { class: "b" }
                    span { class: "c" }
                    span { class: "d" }
                }
            }
        }
    }
}

/// `/notifications`.
#[component]
pub fn NotificationsPage() -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let mut limit = use_signal(|| STEP);
    let mut notices = use_backend_resource(move |backend| {
        let (unread_only, limit) = (*UNREAD_ONLY.read(), limit());
        async move { backend.notices(unread_only, limit).await }
    });
    let count = use_backend_resource(|backend| async move { backend.unread_notices().await });
    let budgets = use_backend_resource(|backend| async move { backend.budgets().await });
    let unread = match count.state() {
        ResourceState::Ready(count) => Some(count.unread),
        _ => None,
    };
    let budgets = match budgets.state() {
        ResourceState::Ready(budgets) => Some(budgets),
        _ => None,
    };
    let open = match api.session() {
        SessionState::SignedIn(session) => session.budget.map(|budget| budget.id),
        _ => None,
    };
    let stale = notices.reload_error();
    let is_stale = stale.is_some();
    let unread_only = *UNREAD_ONLY.read();
    let list = match notices.state() {
        ResourceState::Loading => rsx! {
            NoticeSkeleton {}
        },
        ResourceState::Failed(error) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| notices.restart() }
        },
        ResourceState::Ready(listing) => {
            let shown = u32::try_from(listing.items.len()).unwrap_or(u32::MAX);
            // More was asked for and has not landed: the list stays, the button waits.
            let is_fetching = listing.has_more && shown < limit() && !is_stale;
            let entries: Vec<(String, Entry)> = grouped(
                listing
                    .items
                    .into_iter()
                    .map(|notice| Shown {
                        budget: budget_label(
                            notice.budget_id.as_deref(),
                            open.as_deref(),
                            budgets.as_deref(),
                        ),
                        notice,
                    })
                    .collect(),
            )
            .into_iter()
            .map(|entry| (entry.key(), entry))
            .collect();
            rsx! {
                if entries.is_empty() && unread_only {
                    EmptyState {
                        icon: Icon::Check,
                        title: "Nothing unread",
                        text: "You have seen everything here.",
                        Button {
                            kind: ButtonKind::Quiet,
                            onclick: move |_| *UNREAD_ONLY.write() = false,
                            "Show all"
                        }
                    }
                } else if entries.is_empty() {
                    EmptyState {
                        icon: Icon::Bell,
                        title: "All quiet",
                        text: "When a bank sync, a receipt or other background work needs you, it shows up here.",
                    }
                }
                ul { class: "nlist", role: "list", "aria-label": "Notifications",
                    for (key , entry) in entries {
                        EntryView { key: "{key}", entry, can_write }
                    }
                }
                if listing.has_more {
                    div { class: "addrow",
                        Button {
                            kind: ButtonKind::Quiet,
                            is_busy: is_fetching,
                            onclick: move |_| limit += STEP,
                            "Show more"
                        }
                    }
                }
            }
        }
    };
    rsx! {
        Bar { unread, can_write }
        if let Some(error) = stale {
            Stale { message: error.to_string() }
        }
        {list}
    }
}
