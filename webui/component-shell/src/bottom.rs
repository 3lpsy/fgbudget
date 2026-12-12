use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_sitemap::Place;

use crate::entries::icon;

#[component]
fn Tab(tab: Place, lit: Place, inbox_count: u32, unread: u64) -> Element {
    rsx! {
        Link { to: tab.path(), "aria-current": if tab == lit { "page" } else { "false" },
            Glyph { icon: icon(tab), size: IconSize::Large }
            "{tab.label()}"
            if tab == Place::Inbox && inbox_count > 0 {
                em {
                    "{inbox_count}"
                    span { class: "vh", " to review" }
                }
            }
            if tab == Place::More && unread > 0 {
                em {
                    "{unread}"
                    span { class: "vh", " unread notifications" }
                }
            }
        }
    }
}

/// The phone's bottom bar. A page behind More lights More, where it is listed. The add button
/// sits in the bar's middle, under the thumb, where it can never lie over a figure.
#[component]
pub(crate) fn BottomBar(
    place: Place,
    inbox_count: u32,
    unread: u64,
    onadd: Option<EventHandler<()>>,
) -> Element {
    let lit = place.tab();
    let (before, after) = Place::TABS.split_at(2);
    rsx! {
        nav { class: "tabs", "aria-label": "Main",
            for tab in before.iter().copied() {
                Tab { key: "{tab.label()}", tab, lit, inbox_count, unread }
            }
            if let Some(onadd) = onadd {
                button { class: "add", r#type: "button", "aria-label": "Add transaction", onclick: move |_| onadd.call(()),
                    i { Glyph { icon: Icon::Plus, size: IconSize::Large } }
                }
            }
            for tab in after.iter().copied() {
                Tab { key: "{tab.label()}", tab, lit, inbox_count, unread }
            }
        }
    }
}
