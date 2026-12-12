use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_model::{Notice, NoticeSeverity};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::Place;

use crate::advice::{advice, link};
use crate::detail::detail_lines;
use crate::words::seen_line;

/// What a press on a notice asks the server for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Read,
    Dismiss,
}

/// How much it matters, as a word and for the two that need a look an icon: never color alone.
#[component]
pub(crate) fn Severity(severity: NoticeSeverity) -> Element {
    let class = match severity {
        NoticeSeverity::Error => "nsev err",
        NoticeSeverity::Warning => "nsev warn",
        NoticeSeverity::Info => "nsev",
    };
    rsx! {
        span { class: "{class}",
            if severity != NoticeSeverity::Info {
                Glyph { icon: Icon::Alert, size: IconSize::Small }
            }
            "{severity.label()}"
        }
    }
}

/// What to do next, and the way to the page that does it.
#[component]
pub(crate) fn NextStep(next: String, place: Option<Place>) -> Element {
    rsx! {
        div { class: "nstep",
            p { "{next}" }
            if let Some(place) = place {
                Link { class: "nlink", to: place.path(),
                    "Open {place.label()}"
                    Glyph { icon: Icon::Right, size: IconSize::Small }
                }
            }
        }
    }
}

/// One notice: what happened, where and when, what to do next, and its actions beneath.
/// A press shows on the pressed button until the server answers; a refusal leaves the block.
#[component]
pub(crate) fn NoticeItem(
    notice: Notice,
    can_write: bool,
    #[props(default)] budget: String,
) -> Element {
    let api = use_api();
    let id = notice.id;
    let now = api.clock().now;
    let mut busy = use_signal(|| None::<Act>);
    let mut is_marked = use_signal(|| false);
    let mut is_gone = use_signal(|| false);
    let mut is_open = use_signal(|| false);
    let act = use_callback(move |wanted: Act| {
        if busy.peek().is_some() {
            return;
        }
        let backend = api.backend();
        busy.set(Some(wanted));
        spawn(async move {
            let answer = match wanted {
                Act::Read => backend.mark_notice_read(id).await,
                Act::Dismiss => backend.dismiss_notice(id).await,
            };
            match answer {
                Ok(()) => {
                    match wanted {
                        Act::Read => is_marked.set(true),
                        Act::Dismiss => {
                            is_gone.set(true);
                            api.toast("Dismissed");
                        }
                    }
                    api.changed();
                }
                Err(error) => {
                    // Gone on another device: the list is out of date, so it loads again.
                    if error.is_not_found() {
                        api.changed();
                    }
                    api.handle_error(&error);
                }
            }
            busy.set(None);
        });
    });
    if is_gone() {
        return rsx! {};
    }
    let is_read = notice.is_read || is_marked();
    let is_unread = !is_read;
    let told = advice(&notice, now);
    let place = link(&told, api.is_admin());
    let lines = detail_lines(&notice, now, told.is_reworded);
    let message = told.happened;
    let meta = seen_line(&notice, &budget, now);
    let detail_id = format!("notice-detail-{id}");
    let (pressed, is_shown) = (busy(), is_open());
    rsx! {
        li { class: "nitem", "data-notice": "{notice.code}", "data-unread": "{is_unread}",
            span { class: "ndot", "aria-hidden": "true" }
            div { class: "nmain",
                p { class: "nmsg",
                    if is_unread {
                        span { class: "vh", "Unread. " }
                    }
                    Severity { severity: notice.severity }
                    "{message}"
                }
                p { class: "nmeta", "{meta}" }
            }
            NextStep { next: told.next, place }
            div { class: "nacts",
                if can_write && is_unread {
                    Button {
                        kind: ButtonKind::Quiet,
                        is_busy: pressed == Some(Act::Read),
                        is_disabled: pressed.is_some(),
                        onclick: move |_| act.call(Act::Read),
                        "Mark read"
                    }
                }
                button {
                    class: "nmore",
                    r#type: "button",
                    "aria-expanded": "{is_shown}",
                    "aria-controls": "{detail_id}",
                    onclick: move |_| is_open.toggle(),
                    "Details"
                    Glyph { icon: Icon::Down, size: IconSize::Small }
                }
                if can_write {
                    button {
                        class: "nquiet",
                        r#type: "button",
                        "data-act": "dismiss",
                        disabled: pressed.is_some(),
                        onclick: move |_| act.call(Act::Dismiss),
                        if pressed == Some(Act::Dismiss) {
                            "Dismissing"
                        } else {
                            "Dismiss"
                        }
                    }
                }
            }
            if is_shown {
                dl { class: "ndetail", id: "{detail_id}",
                    for (index , (label , value)) in lines.into_iter().enumerate() {
                        div { key: "{index}",
                            dt { "{label}" }
                            dd { "{value}" }
                        }
                    }
                }
            }
        }
    }
}
