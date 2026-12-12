use dioxus::prelude::*;
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::BackendError;
use fgbudget_webui_provider_backend::{sleep, use_api};
use fgbudget_webui_sitemap::{Offered, Place};

use crate::bottom::BottomBar;
use crate::drawer::{Drawer, DrawerState};
use crate::sidebar::Sidebar;
use crate::status::Toasts;
use crate::top::TopLine;

/// How often the unread badge asks again while nothing else does.
const UNREAD_POLL_MS: u32 = 60_000;

/// How long a failed ask for the server's switches waits before it asks again.
const ABOUT_RETRY_MS: u32 = 10_000;

/// What the inbox's badge counts: the items that wait and the proposals that do.
pub(crate) fn badge(inbox: u32, proposals: Option<u32>) -> u32 {
    inbox.saturating_add(proposals.unwrap_or(0))
}

/// The frame around every signed-in page. One tree for every width: the stylesheet shows the
/// sidebar on a desktop and the bottom bar on a phone. `onadd` opens the new-transaction sheet.
#[component]
pub fn Shell(
    place: Place,
    #[props(into)] title: String,
    /// The account the page is about, whose name is then the title.
    account_id: Option<String>,
    onadd: EventHandler<()>,
    children: Element,
) -> Element {
    let api = use_api();
    let mut drawer = use_signal(|| {
        if place == Place::Assistant {
            DrawerState::Open
        } else {
            DrawerState::Closed
        }
    });
    let mut visited = use_signal(|| place == Place::Assistant);
    let accounts = fgbudget_webui_hook_resource::use_account_directory().resource;
    crate::watch::use_sync_watch(accounts);
    let counts = use_backend_resource(move |backend| {
        // An inbox answer carries the counts after it; only another write needs a request.
        let known = api.known_inbox_counts();
        async move {
            match known {
                Some(counts) => Ok(counts),
                None => backend.inbox_counts().await,
            }
        }
    });
    // Proposals wait in the inbox too; a server without them is never asked for a count.
    let _proposals = use_backend_resource(move |backend| api.look_for_proposals(backend));
    // Switches of the whole server, so they are asked until one answer lands and not again
    // after every write. Until then the optional places stay hidden.
    let offered = use_resource(move || {
        let backend = api.backend();
        async move {
            loop {
                match backend.about().await {
                    Ok(about) => {
                        let features = about.features;
                        return Offered {
                            recurring: features.recurring,
                            mail: features.mail,
                            reference: features.reference,
                            assistant: features.assistant,
                        };
                    }
                    Err(BackendError::Unauthenticated) => return Offered::default(),
                    Err(_) => sleep(ABOUT_RETRY_MS).await,
                }
            }
        }
    });
    let members = use_backend_resource(|backend| async move { backend.members().await });
    let mut notices = use_backend_resource(|backend| async move { backend.unread_notices().await });
    // Background work fails while nobody is writing, so the badge also asks on its own.
    use_future(move || async move {
        loop {
            sleep(UNREAD_POLL_MS).await;
            notices.restart();
        }
    });
    // The shell draws at once; what has not loaded yet is simply not there.
    let accounts = match accounts.state() {
        ResourceState::Ready(accounts) => accounts,
        _ => Vec::new(),
    };
    let inbox_count = match counts.state() {
        ResourceState::Ready(counts) => counts.total,
        _ => 0,
    };
    let inbox_count = badge(inbox_count, api.proposals_waiting());
    let unread = match notices.state() {
        ResourceState::Ready(count) => count.unread,
        _ => 0,
    };
    let members = match members.state() {
        ResourceState::Ready(members) => members,
        _ => Vec::new(),
    };
    let offered = (*offered.read()).unwrap_or_default();
    let title = account_id
        .and_then(|id| accounts.iter().find(|account| account.id == id))
        .map(|account| account.name.clone())
        .unwrap_or(title);
    rsx! {
        div { class: "app",
            Sidebar { place, inbox_count, unread, offered, accounts: accounts.clone(), members: members.clone() }
            div { class: "main",
                TopLine { place, title, accounts, members, onadd, assistant:offered.assistant, is_open:drawer().is_open(), ontoggle:move |_|{visited.set(true); drawer.set(if drawer().is_open(){DrawerState::Closed}else{DrawerState::Open});} }
                main { id: "content", {children} }
            }
            if offered.assistant && visited() { Drawer {state:drawer} }
            BottomBar { place, inbox_count, unread, onadd: api.is_writer().then_some(onadd) }
        }
        Toasts {}
    }
}
