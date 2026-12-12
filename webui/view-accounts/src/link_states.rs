//! What the bank's sheet shows in place of its accounts: a wait, a question, a way to renew.
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Skeleton};

use crate::wait::{BANK_SILENT, LINK_WAIT_SAFE, LINK_WAIT_TITLE, patience};

/// What disconnecting does, said before it is done.
pub(crate) const LEAVE_WORDS: &str = "Its accounts become manual: you enter their transactions yourself. Everything it imported stays.";

/// The bank's daily ceiling: an expected wait, said calmly, with the one way on. `words` say
/// why and when to come back.
#[component]
pub(crate) fn WaitingNote(words: String, onclose: EventHandler<()>) -> Element {
    rsx! {
        div { class: "calm", id: "bank-waiting", role: "status",
            p { class: "ask", "{LINK_WAIT_TITLE}" }
            p { "{words}" }
            p { "{LINK_WAIT_SAFE}" }
        }
        div { class: "foot",
            Button { onclick: move |_| onclose.call(()), "Done" }
        }
    }
}

/// The question before a bank is disconnected, with what happens to what it fed.
#[component]
pub(crate) fn LeaveConfirm(
    name: String,
    is_busy: bool,
    onkeep: EventHandler<()>,
    onleave: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "calm", id: "bank-leave",
            p { class: "ask", "Disconnect {name}?" }
            p { "{LEAVE_WORDS}" }
        }
        div { class: "foot",
            Button { kind: ButtonKind::Quiet, is_disabled: is_busy, onclick: move |_| onkeep.call(()), "Keep connected" }
            Button { kind: ButtonKind::Danger, is_busy, onclick: move |_| onleave.call(()), "Disconnect" }
        }
    }
}

/// A bank whose link ended: what that means and the way to renew it.
#[component]
pub(crate) fn Expired(onreconnect: EventHandler<()>) -> Element {
    rsx! {
        div { class: "rw", id: "bank-expired",
            span { class: "p", "This bank ended its link" }
            span { class: "r",
                Button { kind: ButtonKind::Quiet, onclick: move |_| onreconnect.call(()), "Reconnect" }
            }
            span { class: "c", "Reconnect it to keep its accounts up to date." }
        }
    }
}

/// The bank's accounts on their way: placeholders at once and, under them, one line that
/// keeps its place while empty, so saying the bank is still asked moves nothing.
#[component]
pub(crate) fn AskingBank(waited_secs: u32) -> Element {
    let words = patience(waited_secs).words();
    rsx! {
        Skeleton { rows: 3 }
        p { class: "hint slow", id: "bank-slow", role: "status", "{words}" }
    }
}

/// The bank kept silent and the sheet stopped waiting: what that means for the budget.
#[component]
pub(crate) fn Silent() -> Element {
    rsx! {
        p { class: "hint", id: "bank-silent", role: "status", "{BANK_SILENT}" }
    }
}
