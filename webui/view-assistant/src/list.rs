use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{Button, ButtonKind, ErrorState, Skeleton};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{PageRequest, ago};
use fgbudget_webui_provider_backend::use_api;

use crate::words::meta_line;

/// How many conversations one step of the list shows.
const STEP: u32 = 50;

/// The person's conversations about this budget, last changed first. Nobody else's are here.
#[component]
pub(crate) fn ConversationList(
    open: Option<String>,
    onpick: EventHandler<Option<String>>,
) -> Element {
    let api = use_api();
    let now = api.clock().now;
    let mut size = use_signal(|| STEP);
    let mut list = use_backend_resource(move |backend| {
        let wanted = size();
        async move { backend.conversations_page(PageRequest::first(wanted)).await }
    });
    let rows = match list.state() {
        ResourceState::Loading => rsx! {
            Skeleton { rows: 4 }
        },
        ResourceState::Failed(error) => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| list.restart() }
        },
        ResourceState::Ready(page) if page.items.is_empty() => rsx! {
            p { class: "chat-none faint", "No conversations yet." }
        },
        ResourceState::Ready(page) => rsx! {
            ul { role: "list",
                for conversation in page.items {
                    li { key: "{conversation.id}",
                        button {
                            class: "chat-row",
                            r#type: "button",
                            "aria-current": (open.as_deref() == Some(conversation.id.as_str())).then_some("true"),
                            onclick: {
                                let id = conversation.id.clone();
                                move |_| onpick.call(Some(id.clone()))
                            },
                            span { class: "trunc", "{conversation.title}" }
                            span { class: "faint", "{meta_line(conversation.turns, &ago(now, conversation.updated_at))}" }
                        }
                    }
                }
            }
            if page.next.is_some() && size() < 500 {
                div { class: "addrow",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| size += STEP, "Show more" }
                }
            }
        },
    };
    rsx! {
        nav { class: "chat-list", "aria-label": "Conversations",
            div { class: "chat-new",
                Button {
                    kind: ButtonKind::Quiet,
                    icon: Icon::Plus,
                    onclick: move |_| onpick.call(None),
                    "New conversation"
                }
            }
            {rows}
        }
    }
}
