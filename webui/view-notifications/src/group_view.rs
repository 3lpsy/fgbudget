use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_model::Notice;
use fgbudget_webui_provider_backend::use_api;

use crate::actions::mark_each;
use crate::advice::{advice, link};
use crate::group::{Entry, Shown};
use crate::item::{NextStep, NoticeItem, Severity};
use crate::words::{group_line, marked_words, worst};

/// Several notices about the same thing as one block: the newest speaks for all, and the
/// rest open beneath it.
#[component]
fn NoticeGroup(all: Vec<Shown>, can_write: bool) -> Element {
    let api = use_api();
    let now = api.clock().now;
    let mut is_open = use_signal(|| false);
    let mut is_busy = use_signal(|| false);
    let mark = use_callback(move |ids: Vec<i64>| {
        if *is_busy.peek() {
            return;
        }
        let backend = api.backend();
        is_busy.set(true);
        spawn(async move {
            match mark_each(&*backend, &ids).await {
                Ok(count) => api.toast(marked_words(count)),
                Err(error) => api.handle_error(&error),
            }
            // Loaded again either way: some may have been marked before a refusal.
            api.changed();
            is_busy.set(false);
        });
    });
    let notices: Vec<Notice> = all.iter().map(|shown| shown.notice.clone()).collect();
    let Some(newest) = notices.first().cloned() else {
        return rsx! {};
    };
    let unread: Vec<i64> = notices
        .iter()
        .filter(|notice| !notice.is_read)
        .map(|notice| notice.id)
        .collect();
    let is_unread = !unread.is_empty();
    let told = advice(&newest, now);
    let place = link(&told, api.is_admin());
    let message = told.happened;
    let meta = group_line(&notices, now);
    let list_id = format!("notice-group-{}-{}", newest.source, newest.code);
    let (count, is_shown) = (notices.len(), is_open());
    rsx! {
        li { class: "ngroup", "data-group": "{newest.code}",
            div { class: "nitem", "data-unread": "{is_unread}",
                span { class: "ndot", "aria-hidden": "true" }
                div { class: "nmain",
                    p { class: "nmsg",
                        if is_unread {
                            span { class: "vh", "Unread. " }
                        }
                        Severity { severity: worst(&notices) }
                        "{message}"
                    }
                    p { class: "nmeta", "{meta}" }
                }
                NextStep { next: told.next, place }
                div { class: "nacts",
                    if can_write && is_unread {
                        Button {
                            kind: ButtonKind::Quiet,
                            is_busy: is_busy(),
                            onclick: move |_| mark.call(unread.clone()),
                            "Mark read"
                        }
                    }
                    button {
                        class: "nmore",
                        r#type: "button",
                        "aria-expanded": "{is_shown}",
                        "aria-controls": "{list_id}",
                        onclick: move |_| is_open.toggle(),
                        if is_shown {
                            "Show fewer"
                        } else {
                            "Show all {count}"
                        }
                        Glyph { icon: Icon::Down, size: IconSize::Small }
                    }
                }
            }
            if is_shown {
                ul { class: "nsub", id: "{list_id}", role: "list",
                    for shown in all {
                        NoticeItem {
                            key: "{shown.notice.id}",
                            notice: shown.notice,
                            can_write,
                            budget: shown.budget,
                        }
                    }
                }
            }
        }
    }
}

/// One entry of the list, as the block it is.
#[component]
pub(crate) fn EntryView(entry: Entry, can_write: bool) -> Element {
    match entry {
        Entry::One(shown) => rsx! {
            NoticeItem { notice: shown.notice, can_write, budget: shown.budget }
        },
        Entry::Many(all) => rsx! {
            NoticeGroup { all, can_write }
        },
    }
}
