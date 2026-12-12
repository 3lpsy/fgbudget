use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon};
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem, Sheet};
use fgbudget_webui_model::{RecurringItem, RecurringPatch, RecurringStatus};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::words::moves;

/// The "..." beside the pencil: pause or resume, cancel or reactivate, and delete, which
/// asks first. Escape or a press beside it closes it.
#[component]
pub(crate) fn ItemMenu(item: RecurringItem, ondelete: EventHandler<()>) -> Element {
    let api = use_api();
    let mut is_open = use_signal(|| false);
    let id = item.id.clone();
    let change = use_callback(move |(status, said): (RecurringStatus, &'static str)| {
        is_open.set(false);
        let (backend, id) = (api.backend(), id.clone());
        let patch = RecurringPatch {
            status: Some(status),
            ..RecurringPatch::default()
        };
        api.run(
            async move { backend.update_recurring(&id, patch).await },
            move |_| api.toast(said),
        );
    });
    rsx! {
        div { class: "rmw",
            button {
                class: "icbtn",
                r#type: "button",
                "aria-label": "More for {item.name}",
                title: "More",
                "aria-haspopup": "menu",
                "aria-expanded": "{is_open()}",
                onclick: move |_| {
                    let now = *is_open.peek();
                    is_open.set(!now);
                },
                Glyph { icon: Icon::Dots }
            }
            if is_open() {
                div { class: "rms", onclick: move |_| is_open.set(false) }
                div {
                    class: "rmenu",
                    role: "menu",
                    "aria-label": "{item.name}",
                    tabindex: "-1",
                    onmounted: move |element| async move {
                        let _ = element.set_focus(true).await;
                    },
                    onkeydown: move |event| {
                        if event.key() == Key::Escape {
                            is_open.set(false);
                        }
                    },
                    for (label, status, said) in moves(item.status) {
                        button {
                            key: "{label}",
                            r#type: "button",
                            role: "menuitem",
                            onclick: move |_| change.call((status, said)),
                            "{label}"
                        }
                    }
                    button {
                        class: "dan",
                        r#type: "button",
                        role: "menuitem",
                        onclick: move |_| {
                            is_open.set(false);
                            ondelete.call(());
                        },
                        "Delete"
                    }
                }
            }
        }
    }
}

/// The question before an item is deleted. Its charges stay where they are.
#[component]
pub(crate) fn DeleteSheet(
    item: RecurringItem,
    onclose: EventHandler<()>,
    /// After the delete: the page that showed it has nothing left to show.
    ondeleted: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let (id, name) = (item.id.clone(), item.name.clone());
    let delete = move |_| {
        let (backend, id, name) = (api.backend(), id.clone(), name.clone());
        write.submit(
            async move { backend.delete_recurring(&id).await },
            move |_| format!("Deleted {name}"),
            ondeleted,
        );
    };
    let charges = match item.charges {
        0 => "It has no charges linked.".to_owned(),
        1 => "Its one charge stays as it is.".to_owned(),
        count => format!("Its {count} charges stay as they are."),
    };
    rsx! {
        Sheet { title: "Delete {item.name}?", onclose,
            p { class: "hint", "{charges} Actual clients stop expecting it too." }
            FormProblem { text: write.problem() }
            div { class: "foot",
                Button { kind: ButtonKind::Quiet, onclick: move |_| onclose.call(()), "Keep" }
                Button { kind: ButtonKind::Danger, is_busy: write.is_busy(), onclick: delete, "Delete" }
            }
        }
    }
}
