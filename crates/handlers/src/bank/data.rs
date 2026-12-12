use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_bank_sync_api::{
    BankService, BankSyncError, ConnectionState, ConnectionView, InstitutionCount, LinkView,
    RequestUsage,
};
use fgbudget_guards::ensure_file_administrator;
use fgbudget_orm::file;
use fgbudget_wire::{
    AccountSyncData, BankConnectionData, BankFeedData, BankInstitutionData, SyncState,
};
use fgbudget_wire_meta::ApiError;
use fgbudget_worker_api::WorkerControl;

use crate::errors::{not_found_words, read_error, registry_error};

/// Ensures the actor may manage the budget's banks: its owner, or a server admin. A bank
/// link reaches accounts the budget does not hold, so sharing a budget does not share it.
pub fn ensure_manager(actor: &Actor, file: &file::Model) -> Result<(), ApiError> {
    ensure_file_administrator(actor, file).map_err(|_| {
        ApiError::unauthorized("Only the budget's owner or an admin can manage its banks")
    })
}

pub(crate) fn disabled() -> ApiError {
    ApiError::feature_disabled("Bank sync is off on this server")
}

/// Bank sync, or the refusal an acting endpoint answers without it.
pub(crate) fn bank_of(
    bridge: Option<&Arc<dyn WorkerControl>>,
) -> Result<&dyn BankService, ApiError> {
    bridge.and_then(|worker| worker.bank()).ok_or_else(disabled)
}

// The service's own words for a refusal or an unreachable bridge are not passed on: these
// say the same without anything the bridge or the request supplied.
pub(crate) fn bank_error(error: BankSyncError) -> ApiError {
    match error {
        BankSyncError::Invalid(rule) => ApiError::invalid(rule),
        BankSyncError::NotFound(what) => ApiError::not_found(not_found_words(what)),
        BankSyncError::Refused(_) => ApiError::invalid(
            "The bank bridge refused the setup token: it was used already or is not valid. \
             Make a new one",
        ),
        BankSyncError::Unreachable(_) => {
            ApiError::unavailable("The bank bridge could not be reached. Try again later")
        }
        BankSyncError::Busy => ApiError::conflict("The connection is syncing right now"),
        BankSyncError::RequestLimit { .. } => ApiError::unavailable(
            "The bank bridge's daily request limit is reached. Try again later",
        ),
        BankSyncError::Query(error) => error.into(),
        BankSyncError::Budget(error) => read_error(error),
        BankSyncError::Registry(error) => registry_error(&error),
        other => {
            tracing::error!(error = %other, "bank sync failed");
            ApiError::panic("Internal server error")
        }
    }
}

pub(crate) fn sync_state(state: ConnectionState) -> SyncState {
    match state {
        ConnectionState::Working => SyncState::Ok,
        ConnectionState::Syncing => SyncState::Syncing,
        ConnectionState::NeedsReconnect => SyncState::NeedsReconnect,
        ConnectionState::Failed => SyncState::Failed,
    }
}

fn institution_data(one: InstitutionCount) -> BankInstitutionData {
    BankInstitutionData {
        name: one.name,
        domain: one.domain,
        account_count: one.account_count,
    }
}

fn feed_data(link: &LinkView) -> BankFeedData {
    BankFeedData {
        account_id: link.account_id.clone(),
        bank_data_at: link.balance_date.map(|at| at.timestamp()),
        last_change_at: link.last_change_at.map(|at| at.timestamp()),
        behind: link.is_feed_behind,
    }
}

/// A connection as the API answers it, with its day of requests to the bridge.
pub(crate) fn connection_data(view: ConnectionView, usage: RequestUsage) -> BankConnectionData {
    BankConnectionData {
        state: sync_state(view.state),
        last_sync_at: view.last_sync_at.map(|at| at.timestamp()),
        id: view.id,
        institution: view.institution,
        institutions: view
            .institutions
            .into_iter()
            .map(institution_data)
            .collect(),
        message: view.message,
        account_ids: view.account_ids,
        feeds: view.links.iter().map(feed_data).collect(),
        requests_used: usage.count,
        requests_limit: usage.limit,
        request_frees_at: usage.frees_at.map(|at| at.timestamp()),
    }
}

/// Each connection beside its day of requests, read now: a budget holds a handful.
pub(crate) async fn with_usage(
    bank: &dyn BankService,
    views: Vec<ConnectionView>,
) -> Result<Vec<(ConnectionView, RequestUsage)>, ApiError> {
    let now = Utc::now();
    let mut used = Vec::with_capacity(views.len());
    for view in views {
        let usage = bank
            .request_usage(&view.id, now)
            .await
            .map_err(bank_error)?;
        used.push((view, usage));
    }
    Ok(used)
}

/// How each linked budget account of a file syncs and what its bank last said, by account
/// id. Empty without bank sync: every account is then manual.
pub(crate) async fn account_sync(
    bank: Option<&dyn BankService>,
    file_id: &str,
) -> Result<HashMap<String, AccountSyncData>, ApiError> {
    let Some(bank) = bank else {
        return Ok(HashMap::new());
    };
    let mut linked = HashMap::new();
    for view in bank.connections(file_id).await.map_err(bank_error)? {
        for link in view.links {
            let sync = AccountSyncData {
                state: sync_state(view.state),
                connection_id: Some(view.id.clone()),
                last_sync_at: view.last_sync_at.map(|at| at.timestamp()),
                message: view.message.clone(),
                bank_balance: link.last_balance,
                bank_balance_at: link.last_balance_at.map(|at| at.timestamp()),
                // The account list knows the cleared balance and fills this in.
                difference: None,
                institution: link.institution.map(|found| found.name),
            };
            linked.insert(link.account_id, sync);
        }
    }
    Ok(linked)
}

/// A wait in whole seconds, rounded up, so a client that waits this long is never early.
pub(crate) fn wait_secs(wait: Duration) -> u32 {
    let secs = wait.as_secs() + u64::from(wait.subsec_nanos() > 0);
    u32::try_from(secs).unwrap_or(u32::MAX)
}
