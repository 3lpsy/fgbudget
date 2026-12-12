use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, OffNote, Skeleton, Stale};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};

use crate::list::DocumentList;
use crate::summary::SummaryBand;

/// What the pages say on a server that has reference data switched off.
#[component]
pub(crate) fn Off() -> Element {
    rsx! {
        OffNote {
            id: "reference-off",
            title: "Reference data is off on this server.",
            text: "Turned on, order lists and notes kept here help categorize transactions.",
        }
    }
}

/// A page of the feature while its first answer is out: the skeleton, the off note or the
/// failure. `None` once there is something to show.
pub(crate) fn waiting<T: Clone>(
    state: &ResourceState<T>,
    onretry: EventHandler<()>,
) -> Option<Element> {
    match state {
        ResourceState::Loading => Some(rsx! {
            Skeleton { rows: 8 }
        }),
        ResourceState::Failed(error) if error.is_feature_disabled() => Some(rsx! {
            Off {}
        }),
        ResourceState::Failed(error) => Some(rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| onretry.call(()) }
        }),
        ResourceState::Ready(_) => None,
    }
}

/// `/reference`: the counts and every document, newest first.
#[component]
pub fn ReferencePage() -> Element {
    let mut summary =
        use_backend_resource(|backend| async move { backend.reference_summary().await });
    let retry = use_callback(move |()| summary.restart());
    let stale = summary.reload_error();
    let state = summary.state();
    if let Some(shown) = waiting(&state, retry) {
        return rsx! {
            div { class: "page refp", {shown} }
        };
    }
    let ResourceState::Ready(found) = state else {
        return rsx! {};
    };
    if !found.enabled {
        return rsx! {
            div { class: "page refp",
                Off {}
            }
        };
    }
    rsx! {
        div { class: "page refp",
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            SummaryBand { summary: found.clone() }
            DocumentList { summary: found }
        }
    }
}
