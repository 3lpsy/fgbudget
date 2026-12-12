use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, ListCount, MenuItem, MoreMenu, Options, Select,
    Skeleton, Stale, TextInput, Toolbar,
};
use fgbudget_webui_component_transactions::{SelectToggle, use_selection_here};
use fgbudget_webui_hook_resource::{ResourceState, use_paged_list, use_search};
use fgbudget_webui_model::{MailQuery, MailState, MailSummary};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::account::AccountSheet;
use crate::bar::MailBar;
use crate::paste::PasteSheet;
use crate::rows::{DayRow, MessageHeader, MessageRow};
use crate::words::{by_day, count_line};

/// The states the filter offers, in its order: `None` is every message.
const FILTERS: [Option<MailState>; 6] = [
    Some(MailState::Attention),
    None,
    Some(MailState::Matched),
    Some(MailState::Created),
    Some(MailState::Ignored),
    Some(MailState::Pending),
];

/// The filter's choices with their counts; an empty value is every message.
fn state_options(summary: &MailSummary) -> Options {
    FILTERS
        .into_iter()
        .map(|filter| {
            let value = filter.map_or("", MailState::as_str).to_owned();
            let label = filter.map_or("All", MailState::label);
            let count = filter.map_or(summary.total(), |held| summary.count(held));
            (value, format!("{label} ({count})"))
        })
        .collect()
}

fn state_of(value: &str) -> Option<MailState> {
    FILTERS
        .into_iter()
        .flatten()
        .find(|held| held.as_str() == value)
}

/// The sheet open over the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Paste,
    Account,
}

/// Every message, a step at a time, under the day it came: the filter and search are
/// answered by the server; Select acts on several, Paste reads one a person copied, and the
/// menu leads to the rules and the mail account.
#[component]
pub(crate) fn MessageList(summary: MailSummary, first: Option<MailState>) -> Element {
    let api = use_api();
    let today = api.clock().today;
    let can_write = api.is_writer();
    let selection = use_selection_here();
    let search = use_search();
    let mut state = use_signal(|| first);
    let mut open = use_signal(|| None::<Open>);
    let mut messages = use_paged_list(
        move || MailQuery {
            state: state(),
            search: search.search.cloned(),
        },
        |backend, query, page| async move { backend.mail_page(query, page).await },
    );
    let account = use_callback(move |()| open.set(Some(Open::Account)));
    let nav = use_navigator();
    let rules = use_callback(move |()| {
        let _ = nav.push(path::MAIL_RULES);
    });
    // The rules sit in the menu so the toolbar keeps its search wide on a phone.
    let mut menu = vec![MenuItem::new("Mail rules", rules)];
    if can_write {
        menu.push(MenuItem::new("Mail account", account));
    }
    let toolbar = rsx! {
        Toolbar {
            label: "State",
            search: rsx! {
                TextInput {
                    id: "mail-search",
                    kind: "search",
                    value: search.typed.cloned(),
                    placeholder: "Search",
                    icon: Icon::Search,
                    label: "Search received mail",
                    oninput: search.oninput,
                }
            },
            actions: rsx! {
                if can_write {
                    SelectToggle { selection }
                    Button { kind: ButtonKind::Quiet, icon: Icon::Plus, onclick: move |_| open.set(Some(Open::Paste)), "Paste" }
                }
                MoreMenu { label: "More for received mail", items: menu }
            },
            span { class: if state().is_none() { "chip" } else { "chip on" },
                Select {
                    id: "mail-filter",
                    label: "State",
                    options: state_options(&summary),
                    value: state().map(MailState::as_str).unwrap_or_default(),
                    is_bare: true,
                    onchange: move |value: String| {
                        selection.set_picking(false);
                        state.set(state_of(&value));
                    },
                }
            }
        }
    };
    let sheet = match open() {
        Some(Open::Paste) => rsx! {
            PasteSheet { onclose: move |()| open.set(None) }
        },
        Some(Open::Account) => rsx! {
            AccountSheet { current: summary.account_id.clone(), onclose: move |()| open.set(None) }
        },
        None => rsx! {},
    };
    let stale = messages.reload_error();
    let (asked, listing) = match messages.state() {
        ResourceState::Loading => {
            return rsx! {
                {toolbar}
                Skeleton { rows: 6 }
                {sheet}
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                {toolbar}
                ErrorState { message: error.to_string(), onretry: move |()| messages.restart() }
                {sheet}
            };
        }
        ResourceState::Ready(ready) => ready,
    };
    let shown = listing.items.len();
    let is_narrowed = !asked.search.is_empty() || asked.state.is_some();
    let line = count_line(shown, listing.has_more);
    rsx! {
        if let Some(error) = stale {
            Stale { message: error.to_string() }
        }
        {toolbar}
        MailBar { selection, shown: listing.items.clone() }
        if shown == 0 && !is_narrowed {
            EmptyState { icon: Icon::Mail, title: "No mail yet", text: "Forward a receipt or an order mail to the address above." }
        } else if shown == 0 {
            EmptyState { icon: Icon::Search, title: "Nothing matches",
                Button {
                    kind: ButtonKind::Quiet,
                    onclick: move |_| {
                        search.clear();
                        state.set(None);
                    },
                    "Show all"
                }
            }
        } else {
            div { class: "mtab", id: "mail-list",
                MessageHeader {}
                for (day, rows) in by_day(&listing.items, today) {
                    section { key: "{day}", role: "group", "aria-label": "{day}",
                        DayRow { label: day.clone(), count: rows.len() }
                        for message in rows {
                            MessageRow { key: "{message.id}", message, selection }
                        }
                    }
                }
            }
            ListCount { id: "mail-count", line, shown, has_more: listing.has_more, is_busy: messages.is_reading(), onmore: move |()| messages.more() }
        }
        {sheet}
    }
}
