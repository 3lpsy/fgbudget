use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Picker, Picks};
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_model::{InboxBulkAction, InboxItem, InboxKind};
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::confirm::Asked;
use fgbudget_webui_component_inbox::{RESCAN_MAX, RescanButton};

/// Over the inbox: Select, a hold on a card or a press with a modifier selects cards, and
/// one answer then settles every selected item in one write, once the page has asked.
#[component]
pub fn InboxBar(
    selection: Selection,
    shown: Vec<InboxItem>,
    categories: Picks,
    /// Takes the answer and the selected items: the page asks before it is sent.
    onask: EventHandler<Asked>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    // Leaving the selecting forgets what the last answer said.
    use_effect(move || {
        if !selection.is_picking() {
            write.clear();
        }
    });
    let can_write = api.is_writer();
    use_hook(move || selection.set_listed(can_write));
    use_drop(move || selection.set_listed(false));
    let listed = shown.clone();
    let send = use_callback(move |action: InboxBulkAction| {
        let picked = selection.picked();
        let items = listed
            .iter()
            .filter(|item| picked.contains(&item.id))
            .cloned()
            .collect();
        onask.call(Asked { items, action });
    });
    if !can_write {
        return rsx! {};
    }
    let picked = selection.picked();
    let (count, is_picking) = (picked.len(), selection.is_picking());
    let ids: Vec<String> = shown.iter().map(|item| item.id.clone()).collect();
    selection.set_order(ids.clone());
    let chosen = || shown.iter().filter(|item| picked.contains(&item.id));
    let has_sure = chosen().any(|item| item.sure_suggestion().is_some());
    let has_open = chosen().any(|item| matches!(item.kind, InboxKind::Categorize { .. }));
    let rescannable: Vec<String> = chosen()
        .filter(|item| matches!(item.kind, InboxKind::Categorize { .. }))
        .map(|item| item.id.clone())
        .collect();
    let too_many = rescannable.len() > RESCAN_MAX;
    let has_twin = chosen().any(|item| matches!(item.kind, InboxKind::Duplicate { .. }));
    rsx! {
        if is_picking {
            div { class: "pickbar", role: "region", "aria-label": "Selected items",
                if !write.problem().is_empty() {
                    p { class: "hint warn", role: "alert", id: "sel-refused", "Not done. {write.problem()}" }
                }
                div { class: "pb",
                    span { id: "sel-count", role: "status",
                        if count == 0 { "Select items" } else if count == 1 { "1 item selected" } else { "{count} items selected" }
                    }
                    Button { kind: ButtonKind::Quiet, onclick: move |_| selection.pick_all(ids.clone()), "All shown" }
                    Button {
                        kind: ButtonKind::Quiet,
                        is_disabled: write.is_busy(),
                        onclick: move |_| {
                            write.clear();
                            selection.set_picking(false);
                        },
                        "Done"
                    }
                }
                if too_many {
                    p { class: "hint", role: "status", "Select up to {RESCAN_MAX} categorization items to rescan at once" }
                }
                if count > 0 {
                    div { class: "pa",
                        if has_sure {
                            Button { onclick: move |_| send.call(InboxBulkAction::Accept { always: false }), "Accept suggestions" }
                        }
                        if has_open {
                            RescanButton { ids: rescannable }
                            div { class: "chip",
                                Picker {
                                    id: "sel-category",
                                    label: "Set category",
                                    options: categories,
                                    value: "",
                                    placeholder: "Category",
                                    recent_name: "category",
                                    is_bare: true,
                                    onchange: move |category_id: String| {
                                        send.call(InboxBulkAction::Categorize { category_id, always: false });
                                    },
                                }
                            }
                        }
                        if has_twin {
                            Button { kind: ButtonKind::Quiet, is_disabled: write.is_busy(), onclick: move |_| send.call(InboxBulkAction::KeepBoth), "Not a duplicate" }
                        }
                        Button { kind: ButtonKind::Quiet, is_disabled: write.is_busy(), onclick: move |_| send.call(InboxBulkAction::Dismiss), "Dismiss" }
                    }
                }
            }
        }
    }
}
