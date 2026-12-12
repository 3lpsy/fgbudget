use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, OffNote, Skeleton, Stale};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::MailState;

use crate::list::MessageList;
use crate::summary::SummaryBand;

/// What the pages say on a server that has received mail switched off.
#[component]
pub(crate) fn Off() -> Element {
    rsx! {
        OffNote {
            id: "mail-off",
            title: "Received mail is off on this server.",
            text: "Turned on, forwarded receipts and order mail are matched to transactions here.",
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

/// `/mail`: the counts and every received message, those that wait for a person first.
#[component]
pub fn MailPage() -> Element {
    let mut summary = use_backend_resource(|backend| async move { backend.mail_summary().await });
    let retry = use_callback(move |()| summary.restart());
    let stale = summary.reload_error();
    let state = summary.state();
    if let Some(shown) = waiting(&state, retry) {
        return rsx! {
            div { class: "page mailp", {shown} }
        };
    }
    let ResourceState::Ready(found) = state else {
        return rsx! {};
    };
    if !found.enabled {
        return rsx! {
            div { class: "page mailp",
                Off {}
            }
        };
    }
    // What waits for a person comes first; with nothing waiting, everything does.
    let first = (found.attention > 0).then_some(MailState::Attention);
    rsx! {
        div { class: "page mailp",
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            SummaryBand { summary: found.clone() }
            MessageList { summary: found, first }
        }
    }
}
