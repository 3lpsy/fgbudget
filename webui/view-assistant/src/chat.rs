use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, ConfirmRow, EmptyState, ErrorState, Skeleton, Tag,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::AssistantInfo;
use fgbudget_webui_provider_backend::use_api;

use crate::composer::Composer;
use crate::list::ConversationList;
use crate::talk::{use_send, use_talk};
use crate::thread::{End, Thread};
use crate::words::merged;

/// The conversations beside the open one, the open one's thread, and the composer under it.
/// A phone shows the list in place of the thread when asked.
#[component]
pub(crate) fn Chat(info: AssistantInfo) -> Element {
    let api = use_api();
    let mut talk = use_talk();
    let mut is_listing = use_signal(|| false);
    let mut is_deleting = use_signal(|| false);
    let mut detail = use_backend_resource(move |backend| {
        let open = (talk.open)();
        async move {
            match open {
                Some(id) => backend.conversation(&id).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let send = use_send(talk, api);
    let pick = use_callback(move |id: Option<String>| {
        if talk.pending.peek().is_some() {
            return;
        }
        talk.open.set(id);
        talk.last.set(None);
        talk.problem.set(String::new());
        is_listing.set(false);
        is_deleting.set(false);
    });
    let remove = use_callback(move |id: String| {
        let backend = api.backend();
        api.act("Conversation deleted", async move {
            backend.delete_conversation(&id).await
        });
        pick.call(None);
    });
    let open = (talk.open)();
    let pending = (talk.pending)();
    let last = (talk.last)();
    let read = match detail.state() {
        ResourceState::Ready(found) => found,
        _ => None,
    };
    let messages = open
        .as_deref()
        .map(|id| merged(read.as_ref(), last.as_ref(), id))
        .unwrap_or_default();
    let count = messages.len();
    let title = open.as_ref().and_then(|id| {
        let from_read = read.as_ref().filter(|found| &found.conversation.id == id);
        let from_turn = last.as_ref().filter(|turn| &turn.conversation.id == id);
        from_read
            .map(|found| found.conversation.title.clone())
            .or_else(|| from_turn.map(|turn| turn.conversation.title.clone()))
    });
    let body = match (&open, detail.state()) {
        (Some(_), ResourceState::Failed(error)) if messages.is_empty() => rsx! {
            ErrorState { message: error.to_string(), onretry: move |()| detail.restart() }
        },
        (Some(_), _) if messages.is_empty() && pending.is_none() => rsx! {
            Skeleton { rows: 4 }
        },
        (None, _) if pending.is_none() => rsx! {
            EmptyState {
                icon: Icon::Spark,
                title: "Ask about this budget",
                text: if info.can_propose {
                    "It reads accounts, transactions, plans and rules. You can review suggested changes here or in Proposals."
                } else {
                    "It reads accounts, transactions, plans and rules, and changes nothing."
                },
            }
        },
        _ => rsx! {
            Thread { messages, pending: pending.clone(), streaming:(talk.text)(), steps:(talk.steps)() }
        },
    };
    let heading = title.unwrap_or_else(|| "New conversation".to_owned());
    let can_delete = api.is_writer() && pending.is_none();
    let listing = if is_listing() { " listing" } else { "" };
    rsx! {
        div { class: "chat{listing}",
            ConversationList {
                open: open.clone(),
                onpick: move |id| pick.call(id),
            }
            section { class: "chat-main", "aria-label": "Conversation",
                div { class: "chat-head",
                    span { class: "chat-tolist",
                        Button {
                            kind: ButtonKind::Quiet,
                            icon: Icon::List,
                            onclick: move |_| is_listing.set(true),
                            "Conversations"
                        }
                    }
                    h2 { class: "trunc", "{heading}" }
                    if !info.can_propose {
                        Tag { "Reads only" }
                    }
                    span { class: "sp" }
                    if open.is_some() && can_delete {
                        Button {
                            kind: ButtonKind::Remove,
                            icon: Icon::Trash,
                            onclick: move |_| is_deleting.set(true),
                            "Delete"
                        }
                    }
                    if open.is_some() {
                        Button {
                            kind: ButtonKind::Quiet,
                            icon: Icon::Plus,
                            is_disabled: pending.is_some(),
                            onclick: move |_| pick.call(None),
                            "New"
                        }
                    }
                }
                if let (Some(id), true) = (open.clone(), is_deleting()) {
                    ConfirmRow {
                        question: "Delete this conversation?",
                        consequence: "Its messages are gone for good. Proposals it filed stay.",
                        confirm_label: "Delete",
                        onconfirm: move |()| remove.call(id.clone()),
                        oncancel: move |()| is_deleting.set(false),
                    }
                }
                {body}
                Composer {
                    draft: talk.draft,
                    problem: talk.problem,
                    most: info.max_message_chars,
                    is_busy: pending.is_some(),
                    can_propose: info.can_propose,
                    onsend: move |text| send.call(text),
                    onstop:move |_| { if let Some(stop)=talk.cancel.peek().as_ref(){stop.abort();} },
                }
            }
        }
        End { mark: format!("{}-{}-{}", open.as_deref().unwrap_or(""), count, pending.is_some()) }
    }
}
