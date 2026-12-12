use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_provider_backend::use_api;

use crate::actions::mark_each;
use crate::words::{marked_words, unread_words};

/// Whether the list shows only what is unread. Kept for the visit, so the choice is still
/// there after a look at another page.
pub(crate) static UNREAD_ONLY: GlobalSignal<bool> = Signal::global(|| false);

/// The most notices one "Mark all read" asks for: a page of the API at its largest.
const ALL: u32 = 1_000;

/// One side of the choice between everything and what is unread.
#[component]
fn Side(is_unread: bool, count: Option<u64>) -> Element {
    let is_on = *UNREAD_ONLY.read() == is_unread;
    rsx! {
        button {
            r#type: "button",
            "aria-pressed": "{is_on}",
            "data-show": if is_unread { "unread" } else { "all" },
            onclick: move |_| *UNREAD_ONLY.write() = is_unread,
            if is_unread {
                "Unread"
            } else {
                "All"
            }
            if let Some(count) = count.filter(|count| *count > 0) {
                em { "aria-hidden": "true", "{count}" }
            }
        }
    }
}

/// Above the list: all or unread, the unread count said aloud, and "Mark all read" while
/// anything is unread.
#[component]
pub(crate) fn Bar(unread: Option<u64>, can_write: bool) -> Element {
    let api = use_api();
    let mut is_busy = use_signal(|| false);
    let mark_all = use_callback(move |()| {
        if *is_busy.peek() {
            return;
        }
        let backend = api.backend();
        is_busy.set(true);
        spawn(async move {
            let marked = match backend.notices(true, ALL).await {
                Ok(listing) => {
                    let ids: Vec<i64> = listing.items.iter().map(|notice| notice.id).collect();
                    mark_each(&*backend, &ids).await
                }
                Err(error) => Err(error),
            };
            match marked {
                Ok(count) => api.toast(marked_words(count)),
                Err(error) => api.handle_error(&error),
            }
            // Loaded again either way: some may have been marked before a refusal.
            api.changed();
            is_busy.set(false);
        });
    });
    let said = unread.map(unread_words).unwrap_or_default();
    rsx! {
        div { class: "nbar",
            div { class: "nseg", role: "group", "aria-label": "Which notifications to show",
                Side { is_unread: false }
                Side { is_unread: true, count: unread }
            }
            p { class: "vh", role: "status", "{said}" }
            if can_write && unread.is_some_and(|count| count > 0) {
                Button {
                    kind: ButtonKind::Quiet,
                    is_busy: is_busy(),
                    onclick: move |_| mark_all.call(()),
                    "Mark all read"
                }
            }
        }
    }
}
