use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, OffNote, Skeleton, Stale};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::RecurringSuggestion;
use fgbudget_webui_provider_backend::use_api;

use crate::add::AddSheet;
use crate::breakdown::BreakdownSheet;
use crate::items::Items;
use crate::suggestions::Suggestions;
use crate::summary::SummaryBand;
use crate::upcoming::Upcoming;

/// What the pages say on a server that has recurring items switched off.
#[component]
pub(crate) fn Off() -> Element {
    rsx! {
        OffNote {
            id: "recurring-off",
            title: "Recurring items are off on this server.",
            text: "Turned on, the subscriptions and bills in the history are tracked here.",
        }
    }
}

/// `/recurring`: the totals, what falls due, the suggestions that wait and every item.
#[component]
pub fn RecurringPage() -> Element {
    let api = use_api();
    let today = api.clock().today;
    let mut summary =
        use_backend_resource(|backend| async move { backend.recurring_summary().await });
    // `Some(None)` is a new item, `Some(Some(found))` one prefilled from a suggestion.
    let mut breakdown = use_signal(|| false);
    let mut adding = use_signal(|| None::<Option<RecurringSuggestion>>);
    let stale = summary.reload_error();
    let found = match summary.state() {
        ResourceState::Loading => {
            return rsx! {
                div { class: "page recp",
                    Skeleton { rows: 8 }
                }
            };
        }
        ResourceState::Failed(error) if error.is_feature_disabled() => {
            return rsx! {
                div { class: "page recp",
                    Off {}
                }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                div { class: "page recp",
                    ErrorState { message: error.to_string(), onretry: move |()| summary.restart() }
                }
            };
        }
        ResourceState::Ready(found) => found,
    };
    if !found.enabled {
        return rsx! {
            div { class: "page recp",
                Off {}
            }
        };
    }
    rsx! {
        div { class: "page recp",
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            SummaryBand { summary: found, onbreakdown:move |()|breakdown.set(true) }
            Upcoming { today }
            if found.suggestions > 0 {
                Suggestions { today, onedit: move |from: RecurringSuggestion| adding.set(Some(Some(from))) }
            }
            Items { today, onadd: move |()| adding.set(Some(None)) }
        }
        if breakdown() { BreakdownSheet { onclose:move |()|breakdown.set(false) } }
        if let Some(from) = adding() {
            AddSheet { from, onclose: move |()| adding.set(None) }
        }
    }
}
