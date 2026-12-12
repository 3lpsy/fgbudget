use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_inbox::InboxCard;
use fgbudget_webui_component_kit::{EmptyState, Picks};
use fgbudget_webui_component_transactions::TransactionRow;
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Backend, BackendError, Inbox, TransactionQuery, inbox_window};
use fgbudget_webui_sitemap::path;

/// How many waiting items the rail shows; the rest are a tap away.
pub(crate) const RAIL_ITEMS: usize = 3;

/// What the rail shows of the inbox: the counts and one small page, never the whole list.
pub(crate) async fn waiting(backend: &dyn Backend) -> Result<Inbox, BackendError> {
    Ok(inbox_window(backend, RAIL_ITEMS).await?.inbox)
}

/// The wide screen's right column: what waits in the inbox and what was spent lately. The
/// stylesheet hides it under 1280px, where both have their own tab.
#[component]
pub(crate) fn Rail(categories: Picks) -> Element {
    let inbox = use_backend_resource(|backend| async move { waiting(&*backend).await });
    let recent = use_backend_resource(|backend| async move {
        backend.transactions(TransactionQuery::default(), 6).await
    });
    rsx! {
        aside { class: "rail", "aria-label": "Inbox and recent",
            if let ResourceState::Ready(inbox) = inbox.state() {
                h2 {
                    span { "Inbox" }
                    if inbox.counts.total > 0 {
                        Link { class: "link", to: path::INBOX, "All {inbox.counts.total}" }
                    }
                }
                if inbox.items.is_empty() {
                    EmptyState { icon: Icon::Check, title: "Nothing to review" }
                }
                for item in inbox.items {
                    InboxCard { key: "{item.id}", item, categories: categories.clone(), is_compact: true }
                }
            }
            if let ResourceState::Ready(recent) = recent.state() {
                h2 { class: "gap",
                    span { "Recent" }
                    Link { class: "link", to: path::TRANSACTIONS, "All" }
                }
                for transaction in recent.items {
                    TransactionRow { key: "{transaction.id}", transaction }
                }
            }
        }
    }
}
