use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, IconButton, Select, Skeleton, Stale, Toolbar,
    options,
};
use fgbudget_webui_hook_resource::{ResourceState, use_paged_list};
use fgbudget_webui_model::{LogFilter, LogLevel};
use fgbudget_webui_provider_backend::use_api;

use crate::filters::{RangeChip, RequestChip, SearchField};
use crate::list::LogList;
use crate::offset::offset_at;
use crate::range::range_words;
use crate::sheet::LogRange;
use crate::words::{LEVEL_CHOICES, ORDER_CHOICES};

/// The bar and the list. The search text is a draft until Enter; a level, an order, a range
/// or a request narrows at once and starts again from the top. Scrolling to the end reads
/// the next page behind the cursor and adds it under what is shown.
#[component]
fn Log() -> Element {
    let api = use_api();
    let mut filter = use_signal(LogFilter::default);
    let mut text = use_signal(String::new);
    let mut is_ranging = use_signal(|| false);
    let mut log = use_paged_list(
        move || filter.cloned(),
        |backend, filter, page| async move { backend.logs_page(filter, page).await },
    );
    let mut narrow = move |narrowed: LogFilter| {
        if narrowed == *filter.peek() {
            log.restart();
        } else {
            filter.set(narrowed);
        }
    };
    let search = use_callback(move |()| {
        let narrowed = LogFilter {
            text: text.peek().trim().to_owned(),
            ..filter.peek().clone()
        };
        narrow(narrowed);
    });
    let clear = use_callback(move |()| {
        text.set(String::new());
        if !filter.peek().text.is_empty() {
            let narrowed = LogFilter {
                text: String::new(),
                ..filter.peek().clone()
            };
            narrow(narrowed);
        }
    });
    let request = use_callback(move |id: String| {
        let narrowed = LogFilter {
            request_id: id,
            ..filter.peek().clone()
        };
        narrow(narrowed);
    });
    let level = use_callback(move |chosen: String| {
        let narrowed = LogFilter {
            level: LogLevel::parse(&chosen),
            ..filter.peek().clone()
        };
        narrow(narrowed);
    });
    let order = use_callback(move |chosen: String| {
        let narrowed = LogFilter {
            oldest_first: chosen == ORDER_CHOICES[1].0,
            ..filter.peek().clone()
        };
        narrow(narrowed);
    });
    let range = use_callback(move |(since_ms, until_ms): (Option<i64>, Option<i64>)| {
        is_ranging.set(false);
        let narrowed = LogFilter {
            since_ms,
            until_ms,
            ..filter.peek().clone()
        };
        narrow(narrowed);
    });
    let everything = use_callback(move |()| {
        text.set(String::new());
        narrow(LogFilter::default());
    });
    let shown = filter();
    let is_narrowed = shown != LogFilter::default();
    let chosen = shown.level.map(LogLevel::as_str).unwrap_or_default();
    let ordered = ORDER_CHOICES[usize::from(shown.oldest_first)].0;
    let stale = log.reload_error();
    let clock = api.clock();
    let ranged = range_words(shown.since_ms, shown.until_ms, offset_at, clock.today);
    rsx! {
        Toolbar {
            label: "Narrow the log",
            search: rsx! {
                SearchField {
                    value: text(),
                    oninput: move |typed| text.set(typed),
                    onenter: move |()| search.call(()),
                    onclear: move |()| clear.call(()),
                }
            },
            actions: rsx! {
                IconButton {
                    icon: Icon::Calendar,
                    label: "Time range",
                    onclick: move |_| is_ranging.set(true),
                }
                Button {
                    kind: ButtonKind::Quiet,
                    icon: Icon::Sync,
                    onclick: move |_| log.restart(),
                    "Refresh"
                }
            },
            span { class: if shown.level.is_some() { "chip on" } else { "chip" },
                Select {
                    id: "log-level",
                    label: "Which levels to show",
                    options: options(LEVEL_CHOICES),
                    value: chosen,
                    is_bare: true,
                    onchange: move |chosen: String| level.call(chosen),
                }
            }
            span { class: if shown.oldest_first { "chip on" } else { "chip" },
                Select {
                    id: "log-order",
                    label: "Which records come first",
                    options: options(ORDER_CHOICES),
                    value: ordered,
                    is_bare: true,
                    onchange: move |chosen: String| order.call(chosen),
                }
            }
            if !ranged.is_empty() {
                RangeChip { words: ranged, onremove: move |()| range.call((None, None)) }
            }
            if !shown.request_id.is_empty() {
                RequestChip { id: shown.request_id.clone(), onremove: move |()| request.call(String::new()) }
            }
        }
        if is_ranging() {
            LogRange {
                since_ms: shown.since_ms,
                until_ms: shown.until_ms,
                clock,
                onset: move |ends| range.call(ends),
                onclose: move |()| is_ranging.set(false),
            }
        }
        if let Some(error) = stale {
            Stale { message: error.to_string() }
        }
        {
            match log.state() {
                ResourceState::Loading => rsx! {
                    Skeleton { rows: 10 }
                },
                ResourceState::Failed(error) => rsx! {
                    ErrorState { message: error.to_string(), onretry: move |()| log.restart() }
                },
                ResourceState::Ready((_, listing)) => {
                    rsx! {
                        LogList {
                            items: listing.items,
                            has_more: listing.has_more,
                            is_narrowed,
                            today: clock.today,
                            onrequest: move |id: String| request.call(id),
                            onmore: move |()| log.more(),
                            oneverything: move |()| everything.call(()),
                        }
                    }
                }
            }
        }
    }
}

/// `/logs`. Only an admin's page asks the server anything.
#[component]
pub fn LogsPage() -> Element {
    if !use_api().is_admin() {
        return rsx! {
            EmptyState {
                icon: Icon::Terminal,
                title: "Only admins can see the log",
                text: "The log is for the people who run this server. Notifications shows what needs you.",
            }
        };
    }
    rsx! {
        Log {}
    }
}
