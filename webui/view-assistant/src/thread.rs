use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_inbox::{MOVED, ProposalRows, proposal_undo_toast};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{AssistantMessage, AssistantRole, ToolStep};
use fgbudget_webui_provider_backend::use_api;

use crate::words::{Block, blocks, outcome_word, steps_line};

/// One message's words, kept as sent: plain text, never markup.
#[component]
fn Said(message: AssistantMessage) -> Element {
    let is_person = message.role == AssistantRole::Person;
    let (class, who) = if is_person {
        ("chat-msg me", "You")
    } else {
        ("chat-msg", "Assistant")
    };
    let text = message.text.clone().unwrap_or_default();
    let note = message.ended.and_then(|ended| ended.note());
    rsx! {
        div { class, "data-role": if is_person { "person" } else { "assistant" },
            span { class: "vh", "{who}: " }
            p { class: "chat-text", "{text}" }
            if let Some(note) = note {
                p { class: "chat-note warn",
                    Glyph { icon: Icon::Alert, size: IconSize::Small }
                    "{note}"
                }
            }
        }
    }
}

/// The person can inspect and decide a filed proposal through the same API as the Inbox.
#[component]
fn Filed(step: ToolStep) -> Element {
    let api = use_api();
    let id = step.proposal_id.clone().unwrap_or_default();
    let found = use_backend_resource(move |backend| {
        let id = id.clone();
        async move { backend.proposal(&id).await }
    });
    let mut busy = use_signal(|| false);
    // `shown` is the revision of the preview on screen. Every answer, a refusal too, marks
    // what is loaded stale, so a refused one is read again and the next press sends its new one.
    let decide = use_callback(move |(id, approve, shown): (String, bool, Option<i64>)| {
        if busy() || !api.is_writer() {
            return;
        }
        busy.set(true);
        let backend = api.backend();
        api.run(
            async move {
                Ok(if approve {
                    backend.approve_proposal(&id, shown).await
                } else {
                    backend.reject_proposal(&id).await
                })
            },
            move |answer| {
                if let Ok(mut held) = busy.try_write() {
                    *held = false;
                }
                match answer {
                    Ok(decision) => {
                        api.know_proposals(decision.pending);
                        if approve {
                            proposal_undo_toast(
                                api,
                                "Proposal approved",
                                decision.proposal.undo.into_iter().collect(),
                            );
                        } else {
                            api.toast("Proposal rejected");
                        }
                    }
                    Err(error) => api.handle_error(&error),
                }
            },
        );
    });
    rsx! {
        div { class:"chat-prop",
            strong {"Proposed: {step.summary}"}
            match found.state() {
                ResourceState::Ready(proposal)=>rsx! {
                    if proposal.revised_at.is_some() && proposal.is_pending() {
                        p { role:"status", "{MOVED}" }
                    }
                    ProposalRows {preview:proposal.preview.clone()}
                    if let Some(reason) = &proposal.reason {p {role:"status", "{reason}"}}
                    if proposal.is_pending() && api.is_writer() {
                        button {r#type:"button", disabled:busy(), onclick:{let (id,shown)=(proposal.id.clone(),proposal.revised_at);move |_|decide.call((id.clone(),true,shown))}, "Approve"}
                        button {r#type:"button", disabled:busy(), onclick:move |_|decide.call((proposal.id.clone(),false,None)), "Reject"}
                    } else {span {"{proposal.state.as_str()}"}}
                },
                ResourceState::Failed(error)=>rsx! {span {role:"alert","{error}"}},
                ResourceState::Loading=>rsx! {span {role:"status","Loading preview"}},
            }
        }
    }
}

/// A turn's tool steps as one closed line; opened, each step with its arguments.
#[component]
fn Steps(steps: Vec<ToolStep>) -> Element {
    let line = steps_line(&steps);
    let filed: Vec<ToolStep> = steps
        .iter()
        .filter(|step| step.proposal_id.is_some())
        .cloned()
        .collect();
    rsx! {
        details { class: "chat-steps",
            summary {
                Glyph { icon: Icon::Search, size: IconSize::Small }
                span { class: "trunc", "{line}" }
            }
            ul { role: "list",
                for (index , step) in steps.into_iter().enumerate() {
                    li { key: "{index}",
                        code { class: "code", "{step.name}" }
                        span { class: "chat-args faint trunc", "{step.arguments}" }
                        span { class: "dim", "{step.summary}" }
                        if let Some(word) = outcome_word(step.outcome) {
                            span { class: "tag warn", "{word}" }
                        }
                    }
                }
            }
        }
        for step in filed {
            Filed { key: "{step.proposal_id.clone().unwrap_or_default()}", step }
        }
    }
}

/// The open conversation, oldest first, and the person's words while the answer is out.
#[component]
pub(crate) fn Thread(
    messages: Vec<AssistantMessage>,
    pending: Option<String>,
    streaming: String,
    steps: Vec<AssistantMessage>,
) -> Element {
    let shown = blocks(&messages);
    rsx! {
        div { class: "chat-thread", role: "log", "aria-live": "polite",
            for block in shown {
                match block {
                    Block::Said(message) => rsx! {
                        Said { key: "{message.id}", message }
                    },
                    Block::Steps { key, steps } => rsx! {
                        Steps { key: "s{key}", steps }
                    },
                }
            }
            if let Some(text) = pending {
                div { class: "chat-msg me", "data-role": "person",
                    p { class: "chat-text", "{text}" }
                }
                for msg in steps { if let Some(step)=msg.step {
                    Steps { key:"live-{msg.id}",steps:vec![step]}
                }}
                if !streaming.is_empty() {div {class:"chat-msg", p {class:"chat-text","{streaming}"}}}
                p { class: "chat-wait dim", role: "status",
                    span { class: "spin", "aria-hidden": "true" }
                    "Reading the budget"
                }
            }
        }
    }
}

/// The page's end, mounted anew whenever `mark` changes, so the newest words and the composer
/// come into view together.
#[component]
pub(crate) fn End(mark: String) -> Element {
    // A list of one, so a new mark is a new element rather than the same one kept.
    rsx! {
        for mark in [mark] {
            div {
                key: "{mark}",
                class: "chat-end",
                onmounted: move |element| async move {
                    let options = ScrollToOptions {
                        behavior: ScrollBehavior::Instant,
                        vertical: ScrollLogicalPosition::End,
                        horizontal: ScrollLogicalPosition::Start,
                    };
                    let _ = element.data().scroll_to_with_options(options).await;
                },
            }
        }
    }
}
