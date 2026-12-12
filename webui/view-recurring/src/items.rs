use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, ListCount, Options, Select, Skeleton, Stale,
    TextInput, Toolbar,
};
use fgbudget_webui_hook_resource::{ResourceState, use_paged_list, use_search};
use fgbudget_webui_model::{Date, RecurringQuery, RecurringStatus};
use fgbudget_webui_provider_backend::use_api;

use crate::rows::{GroupRow, ItemHeader, ItemRow};
use crate::words::{count_line, grouped, scan_words};

const STATUSES: [RecurringStatus; 4] = [
    RecurringStatus::Active,
    RecurringStatus::Paused,
    RecurringStatus::Cancelled,
    RecurringStatus::Ended,
];

fn status_options() -> Options {
    let all = std::iter::once((String::new(), "All statuses".to_owned()));
    let each = STATUSES
        .into_iter()
        .map(|status| (status.as_str().to_owned(), status.label().to_owned()));
    all.chain(each).collect()
}

fn status_of(value: &str) -> Option<RecurringStatus> {
    STATUSES.into_iter().find(|status| status.as_str() == value)
}

/// Every item, a step at a time, under its status: search and the status filter are
/// answered by the server; Scan looks for new series, Add opens the new-item sheet.
#[component]
pub(crate) fn Items(today: Date, onadd: EventHandler<()>) -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let search = use_search();
    let mut status = use_signal(|| None::<RecurringStatus>);
    let mut items = use_paged_list(
        move || RecurringQuery {
            status: status(),
            search: search.search.cloned(),
        },
        |backend, query, page| async move { backend.recurring_page(query, page).await },
    );
    let scan = move |_| {
        let backend = api.backend();
        api.run(
            async move { backend.scan_recurring().await },
            move |found| {
                api.toast(scan_words(found));
            },
        );
    };
    let toolbar = rsx! {
        Toolbar {
            label: "Recurring items",
            search: rsx! {
                TextInput {
                    id: "rec-search",
                    kind: "search",
                    value: search.typed.cloned(),
                    placeholder: "Search",
                    icon: Icon::Search,
                    label: "Search recurring items",
                    oninput: search.oninput,
                }
            },
            actions: rsx! {
                if can_write {
                    Button { kind: ButtonKind::Quiet, icon: Icon::Sync, onclick: scan, "Scan" }
                    Button { icon: Icon::Plus, onclick: move |_| onadd.call(()), "Add" }
                }
            },
            span { class: if status().is_none() { "chip" } else { "chip on" },
                Select {
                    id: "rec-status",
                    label: "Status",
                    options: status_options(),
                    value: status().map(RecurringStatus::as_str).unwrap_or_default(),
                    is_bare: true,
                    onchange: move |value: String| status.set(status_of(&value)),
                }
            }
        }
    };
    let stale = items.reload_error();
    let (asked, listing) = match items.state() {
        ResourceState::Loading => {
            return rsx! {
                {toolbar}
                Skeleton { rows: 6 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                {toolbar}
                ErrorState { message: error.to_string(), onretry: move |()| items.restart() }
            };
        }
        ResourceState::Ready(ready) => ready,
    };
    let shown = listing.items.len();
    let is_narrowed = !asked.search.is_empty() || asked.status.is_some();
    let line = count_line(shown, listing.has_more, "item", "items");
    rsx! {
        if let Some(error) = stale {
            Stale { message: error.to_string() }
        }
        {toolbar}
        if shown == 0 && !is_narrowed {
            EmptyState { icon: Icon::Calendar, title: "No recurring items yet", text: "Scan finds subscriptions and bills in the history." }
        } else if shown == 0 {
            EmptyState { icon: Icon::Search, title: "Nothing matches",
                Button {
                    kind: ButtonKind::Quiet,
                    onclick: move |_| {
                        search.clear();
                        status.set(None);
                    },
                    "Clear filters"
                }
            }
        } else {
            div { class: "rtab",
                ItemHeader {}
                for (group, rows) in grouped(&listing.items) {
                    section { key: "{group.as_str()}", "aria-label": "{group.label()}",
                        GroupRow { status: group, count: rows.len() }
                        for item in rows {
                            ItemRow { key: "{item.id}", item, today }
                        }
                    }
                }
            }
            ListCount { id: "rec-count", line, shown, has_more: listing.has_more, is_busy: items.is_reading(), onmore: move |()| items.more() }
        }
    }
}
