use dioxus::prelude::*;
use fgbudget_webui_component_kit::{ErrorState, OffNote, Skeleton};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};

use crate::chat::Chat;

/// What the page says on a server that has the assistant switched off.
#[component]
fn Off() -> Element {
    rsx! {
        OffNote {
            id: "assistant-off",
            title: "The assistant is off on this server.",
            text: "Turned on, it answers questions about this budget and suggests changes for you to approve.",
        }
    }
}

/// `/assistant`: the person's conversations about this budget, and one open to talk in.
#[component]
pub fn AssistantPage() -> Element {
    let mut info = use_backend_resource(|backend| async move { backend.assistant().await });
    let shown = match info.state() {
        ResourceState::Loading => rsx! {
            Skeleton { rows: 6 }
        },
        ResourceState::Failed(error) if error.is_feature_disabled() => rsx! {
            Off {}
        },
        ResourceState::Failed(error) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| info.restart() }
        },
        ResourceState::Ready(found) if !found.enabled => rsx! {
            Off {}
        },
        ResourceState::Ready(found) => rsx! {
            Chat { info: found }
        },
    };
    rsx! {
        div { class: "page chatp", {shown} }
    }
}
