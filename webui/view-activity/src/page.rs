use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    EmptyState, ErrorState, ListCount, Section, Select, Skeleton, Stale, Toolbar, options,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource, use_paged_list};
use fgbudget_webui_model::{ActivityFilter, ago};
use fgbudget_webui_provider_backend::use_api;

use crate::words::{KIND_CHOICES, count_line, headline, meta_line, narrowed, people_choices};

/// The two filters and the list, newest first. A pick narrows at once and starts again from
/// the first step; reaching the end adds the next.
#[component]
fn Log() -> Element {
    let now = use_api().clock().now;
    let mut filter = use_signal(ActivityFilter::default);
    let mut entries = use_paged_list(
        move || filter.cloned(),
        |backend, filter, page| async move { backend.activity_page(filter, page).await },
    );
    let members = use_backend_resource(|backend| async move { backend.members().await });
    let people = match members.state() {
        ResourceState::Ready(members) => people_choices(&members),
        _ => people_choices(&[]),
    };
    let shown = filter();
    let (action, user) = (
        shown.action.clone().unwrap_or_default(),
        shown.user_id.clone().unwrap_or_default(),
    );
    let mut narrow = move |wanted: ActivityFilter| {
        if wanted != *filter.peek() {
            filter.set(wanted);
        }
    };
    let stale = entries.reload_error();
    let (kept_user, kept_action) = (user.clone(), action.clone());
    let body = match entries.state() {
        ResourceState::Loading => rsx! {
            Skeleton { rows: 8 }
        },
        ResourceState::Failed(error) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| entries.restart() }
        },
        ResourceState::Ready((_, listing)) if listing.items.is_empty() => {
            let is_narrowed = shown != ActivityFilter::default();
            rsx! {
                EmptyState {
                    icon: Icon::List,
                    title: if is_narrowed { "Nothing of this kind" } else { "Nothing yet" },
                    text: "Proposals, changes to recurring items and the tools connected clients call are listed here as they happen.",
                }
            }
        }
        ResourceState::Ready((_, listing)) => {
            let count = listing.items.len();
            let line = count_line(count, listing.has_more);
            rsx! {
                Section { title: "Activity",
                    for entry in listing.items {
                        div { key: "{entry.id}", class: "rw", "data-action": "{entry.action}",
                            // A failed apply's headline is long; it wraps rather than lose its end.
                            span { class: "p", "{headline(&entry)}" }
                            span { class: "r", "{ago(now, entry.at)}" }
                            span { class: "c trunc", "{meta_line(&entry)}" }
                        }
                    }
                }
                ListCount { id: "activity-count", line, shown: count, has_more: listing.has_more, is_busy: entries.is_reading(), onmore: move |()| entries.more() }
            }
        }
    };
    rsx! {
        div { class: "page activity",
            Toolbar { label: "Narrow the activity",
                span { class: if action.is_empty() { "chip" } else { "chip on" },
                    Select {
                        id: "activity-kind",
                        label: "Which kind to show",
                        options: options(KIND_CHOICES),
                        value: action.clone(),
                        is_bare: true,
                        onchange: move |chosen: String| narrow(narrowed(&chosen, &kept_user)),
                    }
                }
                span { class: if user.is_empty() { "chip" } else { "chip on" },
                    Select {
                        id: "activity-person",
                        label: "Whose to show",
                        options: people,
                        value: user.clone(),
                        is_bare: true,
                        onchange: move |chosen: String| narrow(narrowed(&kept_action, &chosen)),
                    }
                }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            {body}
        }
    }
}

/// `/settings/activity`. Only an admin's page asks the server anything.
#[component]
pub fn ActivityPage() -> Element {
    if !use_api().is_admin() {
        return rsx! {
            EmptyState {
                icon: Icon::List,
                title: "Only admins can see the activity",
                text: "It lists what proposals and the other features did to the budget.",
            }
        };
    }
    rsx! {
        Log {}
    }
}
