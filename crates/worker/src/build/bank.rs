use std::sync::Arc;
use std::time::Duration;

use fgbudget_bank_sync::{BankSync, SealKey, Settings};
use fgbudget_config::{Bridge, Tz, read_secret_file};
use fgbudget_import::ManualMatch;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_simplefin::{Limits, ProtocolVersion};

use super::http::{Timeouts, client};
use crate::WorkerError;

/// Bank sync, when it is switched on. Its key is read once, here.
pub(crate) fn bank_sync(
    config: &Bridge,
    db: &DbConnection,
    budgets: &Arc<Registry>,
    timezone: Tz,
) -> Result<Option<Arc<BankSync>>, WorkerError> {
    let (true, Some(key_file)) = (config.bank_sync.enabled, &config.bank_sync.key_file) else {
        return Ok(None);
    };
    let secret = read_secret_file("bank_sync.key_file", key_file)
        .map_err(|error| WorkerError::Setup(error.to_string()))?;
    let key = SealKey::from_hex(secret.expose())
        .map_err(|error| WorkerError::setup("bank_sync.key_file", error))?;
    let limits = Limits {
        request_timeout: Duration::from_secs(config.simplefin.request_timeout_secs),
        max_body_bytes: config.simplefin.max_body_bytes,
        max_range_days: config.simplefin.max_range_days,
        max_windows: config.simplefin.max_windows,
        max_redirects: config.simplefin.max_redirects,
        is_sibling_redirect_followed: config.simplefin.redirect_sibling_hosts,
    };
    let sync = &config.bank_sync;
    let settings = Settings {
        include_pending: sync.include_pending,
        overlap_days: sync.overlap_days,
        first_sync_days: sync.first_sync_days,
        // One sync never asks for more than the client may split into its windows.
        max_span_days: limits
            .max_range_days
            .saturating_mul(limits.max_windows)
            .saturating_sub(3)
            .max(1),
        max_daily_requests: config.simplefin.max_daily_requests,
        // Never longer than any other request to the bridge is given.
        accounts_timeout: Duration::from_secs(config.simplefin.accounts_timeout_secs)
            .min(limits.request_timeout),
        manual_match: ManualMatch {
            tolerance_minor: sync.match_tolerance_minor,
            tolerance_bps: sync.match_tolerance_percent.saturating_mul(100),
            days: sync.match_days,
        },
        duplicate_percent: sync.duplicate_percent,
        duplicate_days: sync.duplicate_days,
        transfer_days: config.merge.window_days,
        stale_days: sync.stale_days,
        // The bridge's guide asks for `version=2` on every read, so unset is 2.
        protocol_version: match config.simplefin.protocol_version {
            Some(1) => Some(ProtocolVersion::V1),
            _ => Some(ProtocolVersion::V2),
        },
        timezone,
        accounts_cache_secs: sync.accounts_cache_secs,
        max_connections: sync.max_connections,
    };
    let http = client(
        "simplefin.ca_file",
        true,
        config.simplefin.ca_file.as_deref(),
        Timeouts::from_secs(
            config.simplefin.connect_timeout_secs,
            config.simplefin.request_timeout_secs,
        ),
    )?;
    let bank = BankSync::new(db.clone(), Arc::clone(budgets), http, limits, key, settings)
        .map_err(|error| WorkerError::setup("bank_sync", error))?;
    Ok(Some(bank))
}
