use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, IconButton, Tag};
use fgbudget_webui_model::{Account, Member};
use fgbudget_webui_provider_backend::{use_api, use_last_month};
use fgbudget_webui_sitemap::Place;

use crate::status::{Avatars, SyncIndicator};

/// The month the budget shows, with a step to either side.
#[component]
fn MonthSwitcher() -> Element {
    let api = use_api();
    let month = api.month();
    let last_month = use_last_month();
    rsx! {
        h1 {
            IconButton { icon: Icon::Left, label: "Previous month", onclick: move |_| api.set_month(month.previous()) }
            span { id: "month", "aria-live": "polite", "{month.title()}" }
            IconButton { icon: Icon::Right, label: "Next month", disabled: month >= last_month, onclick: move |_| api.set_month(month.next()) }
        }
    }
}

/// The line above every page: what it is, and on a phone the sync state and the people.
#[component]
pub(crate) fn TopLine(
    place: Place,
    title: String,
    accounts: Vec<Account>,
    members: Vec<Member>,
    onadd: EventHandler<()>,
    assistant: bool,
    is_open: bool,
    ontoggle: EventHandler<()>,
) -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    rsx! {
        header { class: "top",
            if place == Place::Budget {
                MonthSwitcher {}
            } else {
                h1 { "{title}" }
            }
            if let Some(reason) = api.read_only_reason() {
                span { class: "ro", title: reason, "aria-label": reason,
                    Tag { "Read only" }
                }
            }
            span { class: "sp" }
            SyncIndicator { accounts, is_phone: true }
            if assistant {
                button { class:"assistant-toggle", r#type:"button", title:"Assistant", "aria-label":"Assistant", "aria-controls":"assistant-drawer", "aria-expanded":is_open,
                    onclick: move |_| ontoggle.call(()), Glyph { icon:Icon::Spark, size:IconSize::Small }
                }
            }
            if can_write {
                span { class: "tools",
                    Button { icon: Icon::Plus, onclick: move |_| onadd.call(()), "Add transaction" }
                }
            }
            Avatars { members, is_phone: true }
        }
    }
}
