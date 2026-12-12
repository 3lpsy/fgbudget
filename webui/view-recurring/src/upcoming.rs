use dioxus::prelude::*;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Section, SectionError, SectionWaiting, Tag, Tone,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Date, RecurringDue};
use fgbudget_webui_money::amount;
use fgbudget_webui_sitemap::path;

use crate::rows::FlagTags;
use crate::words::day_words;

/// How far ahead the list looks.
const DAYS: u32 = 30;
/// How many dates show before the rest are asked for, so the items stay near the top.
const SHOWN: usize = 6;

/// One occurrence that falls due: its item's name, the date and the amount; an overdue one
/// also shows its item's flags.
#[component]
fn DueRow(due: RecurringDue, today: Date) -> Element {
    let is_overdue = due.date < today;
    let flags = due.flags;
    rsx! {
        Link { class: "rw rdue", to: path::recurring(&due.item_id),
            span { class: "p trunc", "{due.name}" }
            span { class: "r n", "{amount(due.amount)}" }
            span { class: "c",
                span { class: if is_overdue { "warn" }, "{day_words(due.date, today)}" }
                // Its item's flags say why it is late; a later date of the same item has none.
                if is_overdue {
                    FlagTags { flags }
                    if !flags.missed {
                        Tag { tone: Tone::Warn, "Overdue" }
                    }
                }
            }
        }
    }
}

/// What falls due in the next 30 days, overdue first, then soonest first.
#[component]
pub(crate) fn Upcoming(today: Date) -> Element {
    let mut is_all = use_signal(|| false);
    let mut due = use_backend_resource(move |backend| async move {
        let mut upcoming = backend.recurring_upcoming(DAYS).await?;
        upcoming.due.sort_by_key(|due| due.date);
        Ok(upcoming.due)
    });
    let rows = match due.state() {
        ResourceState::Loading => {
            return rsx! {
                SectionWaiting { title: "Upcoming", rows: 3 }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                SectionError { title: "Upcoming", error: error.to_string(), onretry: move |()| due.restart() }
            };
        }
        ResourceState::Ready(ready) => ready,
    };
    let total: i64 = rows.iter().map(|due| due.amount).sum();
    let total = if rows.is_empty() {
        String::new()
    } else {
        amount(total)
    };
    let shown = if is_all() {
        rows.len()
    } else {
        rows.len().min(SHOWN)
    };
    let more = if is_all() {
        "Show fewer".to_owned()
    } else {
        format!("Show all {}", rows.len())
    };
    rsx! {
        Section { title: "Upcoming", total,
            if rows.is_empty() {
                p { class: "body dim", "Nothing falls due in the next {DAYS} days." }
            }
            div { class: "rdues",
                for due in rows.iter().take(shown).cloned() {
                    DueRow { key: "{due.item_id}-{due.date}", due, today }
                }
            }
            if rows.len() > SHOWN {
                div { class: "count",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| is_all.set(!is_all()), "{more}" }
                }
            }
        }
    }
}
