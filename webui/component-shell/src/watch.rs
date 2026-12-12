use dioxus::prelude::*;
use fgbudget_webui_hook_resource::{BackendResource, ResourceState, is_any_loading};
use fgbudget_webui_model::{Account, SyncState};
use fgbudget_webui_provider_backend::{is_hidden, sleep, use_api};

/// How long between two looks at a sync that is under way.
const EVERY_MS: u32 = 2_000;

fn is_syncing(accounts: BackendResource<Vec<Account>>) -> bool {
    match accounts.state() {
        ResourceState::Ready(accounts) => accounts
            .iter()
            .any(|account| account.sync.state == SyncState::Syncing),
        _ => false,
    }
}

/// A bank sync runs on after it was asked for and brings things to every page. While an
/// account reads as syncing, once more after the last one did, and for the looks a request is
/// owed, everything is loaded again every two seconds. Otherwise nothing is asked: it reads
/// the accounts the shell holds, and without bank sync none of them ever syncs.
pub(crate) fn use_sync_watch(accounts: BackendResource<Vec<Account>>) {
    let api = use_api();
    use_future(move || async move {
        let mut was_syncing = false;
        loop {
            sleep(EVERY_MS).await;
            // A hidden tab loads again when it is shown, and a look while the page still loads
            // would cancel its fetches before they land: both wait for a later look.
            if is_hidden() || is_any_loading() {
                continue;
            }
            let now_syncing = is_syncing(accounts);
            let is_owed = api.take_sync_look();
            // A page may have loaded just before the sync ended: one more look shows its end.
            if now_syncing || was_syncing || is_owed {
                api.changed();
            }
            was_syncing = now_syncing;
        }
    });
}
