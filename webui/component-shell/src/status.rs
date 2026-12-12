use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::ToastView;
use fgbudget_webui_model::{Account, Member};
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::entries::sync_summary;

/// How fresh the bank data is. It leads to Accounts, where a stale link is mended.
#[component]
pub(crate) fn SyncIndicator(accounts: Vec<Account>, #[props(default)] is_phone: bool) -> Element {
    let summary = sync_summary(&accounts, use_api().clock().now);
    let tone = if summary.needs_attention { " bad" } else { "" };
    let phone = if is_phone { " phone" } else { "" };
    rsx! {
        Link { class: "syncst{tone}{phone}", to: path::ACCOUNTS, "aria-label": "{summary.text}", title: "{summary.text}",
            Glyph { icon: if summary.needs_attention { Icon::Alert } else { Icon::Sync }, size: if is_phone { IconSize::Regular } else { IconSize::Small } }
            span { class: "lbl", "{summary.text}" }
        }
    }
}

/// The people who share the budget, as initials; the first is the one signed in.
#[component]
pub(crate) fn Avatars(members: Vec<Member>, #[props(default)] is_phone: bool) -> Element {
    let mut members = members;
    members.sort_by_key(|member| !member.is_you);
    let names: Vec<&str> = members
        .iter()
        .map(|member| member.display_name.as_str())
        .collect();
    let label = format!("Shared by {}", names.join(" and "));
    rsx! {
        Link { class: if is_phone { "who phone" } else { "who" }, to: path::SETTINGS, "aria-label": "{label}", title: "{label}",
            for member in members.iter() {
                i { key: "{member.user_id}", "aria-hidden": "true",
                    {member.display_name.chars().next().map(|letter| letter.to_uppercase().to_string()).unwrap_or_default()}
                }
            }
        }
    }
}

/// The toast region. It is always in the page, so a screen reader hears what lands in it.
#[component]
pub(crate) fn Toasts() -> Element {
    let api = use_api();
    rsx! {
        div { class: "toasts", "aria-live": "polite",
            for toast in api.toasts() {
                ToastView {
                    key: "{toast.id}",
                    text: toast.text.clone(),
                    is_error: toast.is_error,
                    action: toast.action.as_ref().map(|action| action.label.to_owned()),
                    onaction: move |()| {
                        // Spent with the press: an undo is made once.
                        api.dismiss(toast.id);
                        if let Some(action) = &toast.action {
                            action.call();
                        }
                    },
                    ondismiss: move |()| api.dismiss(toast.id),
                }
            }
        }
    }
}
