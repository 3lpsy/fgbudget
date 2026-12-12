use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, EmptyState};
use fgbudget_webui_model::{Date, LogEntry};

use crate::row::{LogHead, LogRow};

/// The records on screen. While the log goes on, its end is a mark that asks for the next
/// page when it scrolls into view; it is made again after every page, so a page too short to
/// push it out of view asks again.
#[component]
pub(crate) fn LogList(
    items: Vec<LogEntry>,
    has_more: bool,
    is_narrowed: bool,
    today: Date,
    onrequest: EventHandler<String>,
    onmore: EventHandler<()>,
    oneverything: EventHandler<()>,
) -> Element {
    let shown = items.len();
    rsx! {
        if items.is_empty() && is_narrowed {
            EmptyState {
                icon: Icon::Search,
                title: "No records match",
                text: "Try a wider level, other words or another time.",
                Button {
                    kind: ButtonKind::Quiet,
                    onclick: move |_| oneverything.call(()),
                    "Show everything"
                }
            }
        } else if items.is_empty() {
            EmptyState {
                icon: Icon::Terminal,
                title: "Nothing logged yet",
                text: "What the server logs shows here.",
            }
        } else {
            LogHead {}
        }
        ul { class: "llist", role: "list", "aria-label": "Log records",
            for entry in items {
                LogRow {
                    key: "{entry.seq}",
                    entry,
                    today,
                    onrequest: move |id: String| onrequest.call(id),
                }
            }
        }
        for mark in has_more.then_some(shown) {
            div {
                key: "{mark}",
                class: "lmore",
                role: "status",
                onvisible: move |event: Event<VisibleData>| {
                    if event.data().is_intersecting().unwrap_or(false) {
                        onmore.call(());
                    }
                },
                "Loading more"
            }
        }
    }
}
