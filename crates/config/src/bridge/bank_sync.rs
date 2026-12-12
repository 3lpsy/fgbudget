use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use super::SimplefinConfig;
use super::links::links;
use super::paths::{path, word};
use crate::ConfigError;
use crate::budgets::ensure_default_budget;
use crate::env::Env;

/// The `[bank_sync]` settings: when banks are asked and how their rows are imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankSyncConfig {
    /// Off: no bank is linked, seeded or synced, whatever else is set here.
    pub enabled: bool,
    /// A file holding a SimpleFIN setup token, claimed once when the worker starts and
    /// `budget` has no connection yet.
    pub simplefin_setup_token_file: Option<PathBuf>,
    /// The budget file a seeded connection belongs to. Unset: `default_budget`.
    pub budget: Option<String>,
    /// Bank account (its name or id at the bridge) to budget account name, linked when the
    /// worker starts and both exist.
    pub links: Vec<(String, String)>,
    /// A file holding the key bank access URLs are encrypted with: 64 hexadecimal characters.
    /// Unset: no bank can be linked or synced.
    pub key_file: Option<PathBuf>,
    /// How long after a sync a connection is asked again. The bridge allows about 24
    /// requests a day, so no less than an hour.
    pub interval_secs: u64,
    /// The least time between two syncs of a connection, a requested one included.
    pub manual_gap_secs: u64,
    /// Import transactions the bank has not posted yet, as uncleared. On unless set off.
    pub include_pending: bool,
    /// Days before the last sync that are asked for again.
    pub overlap_days: u32,
    /// How far back a newly linked account starts.
    pub first_sync_days: u32,
    /// A bank row matches a hand-entered one whose amount differs by at most this, in minor
    /// units, or by `match_tolerance_percent` of the bank's amount. Both 0: exact amounts only.
    pub match_tolerance_minor: i64,
    pub match_tolerance_percent: u32,
    /// And whose date is within this many days.
    pub match_days: u32,
    /// A possible duplicate is reported up to this share of the bank's amount apart.
    pub duplicate_percent: u32,
    pub duplicate_days: u32,
    /// An account whose data at the bridge is older than this many days is said to be behind
    /// and read further back; 0 never says so.
    pub stale_days: u32,
    /// How long a bank's account list is served again without asking the bridge; 0 always asks.
    pub accounts_cache_secs: u32,
    /// The most connections one budget file holds.
    pub max_connections: u32,
}

/// The `[bank_sync]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BankSyncFile {
    pub enabled: Option<bool>,
    pub simplefin_setup_token_file: Option<PathBuf>,
    pub budget: Option<String>,
    pub links: Option<BTreeMap<String, String>>,
    pub key_file: Option<PathBuf>,
    pub interval_secs: Option<u64>,
    pub manual_gap_secs: Option<u64>,
    pub include_pending: Option<bool>,
    pub overlap_days: Option<u32>,
    pub first_sync_days: Option<u32>,
    pub match_tolerance_minor: Option<i64>,
    pub match_tolerance_percent: Option<u32>,
    pub match_days: Option<u32>,
    pub duplicate_percent: Option<u32>,
    pub duplicate_days: Option<u32>,
    pub stale_days: Option<u32>,
    pub accounts_cache_secs: Option<u32>,
    pub max_connections: Option<u32>,
}

pub(crate) fn resolve(
    file: BankSyncFile,
    env: &Env,
    simplefin: &SimplefinConfig,
) -> Result<BankSyncConfig, ConfigError> {
    // One sync must fit the requests the client may split it into.
    let longest = simplefin
        .max_range_days
        .saturating_mul(simplefin.max_windows)
        .saturating_sub(3);
    let first_sync_days = env.number(
        "FGBUDGET_BANK_SYNC_FIRST_SYNC_DAYS",
        file.first_sync_days,
        90,
        1..=3650,
    )?;
    if first_sync_days > longest {
        return Err(ConfigError::new(
            "FGBUDGET_BANK_SYNC_FIRST_SYNC_DAYS is longer than the SimpleFIN range and window limits allow",
        ));
    }
    let enabled = env.setting("FGBUDGET_BANK_SYNC_ENABLED", file.enabled, false)?;
    let key_file = path(env, "FGBUDGET_BANK_SYNC_KEY_FILE", file.key_file)?;
    if enabled && key_file.is_none() {
        return Err(ConfigError::new("bank_sync.enabled needs key_file"));
    }
    let budget = word(env, "FGBUDGET_BANK_SYNC_BUDGET", file.budget)?;
    if let Some(id) = &budget {
        ensure_default_budget(id)
            .map_err(|_| ConfigError::new("FGBUDGET_BANK_SYNC_BUDGET is not a budget file id"))?;
    }
    Ok(BankSyncConfig {
        enabled,
        simplefin_setup_token_file: path(
            env,
            "FGBUDGET_BANK_SYNC_SIMPLEFIN_SETUP_TOKEN_FILE",
            file.simplefin_setup_token_file,
        )?,
        budget,
        links: links(env, file.links)?,
        key_file,
        interval_secs: env.number(
            "FGBUDGET_BANK_SYNC_INTERVAL_SECS",
            file.interval_secs,
            21_600,
            3600..=604_800,
        )?,
        manual_gap_secs: env.number(
            "FGBUDGET_BANK_SYNC_MANUAL_GAP_SECS",
            file.manual_gap_secs,
            900,
            60..=86_400,
        )?,
        include_pending: env.setting(
            "FGBUDGET_BANK_SYNC_INCLUDE_PENDING",
            file.include_pending,
            true,
        )?,
        overlap_days: env.number(
            "FGBUDGET_BANK_SYNC_OVERLAP_DAYS",
            file.overlap_days,
            10,
            0..=60,
        )?,
        first_sync_days,
        match_tolerance_minor: env.number(
            "FGBUDGET_BANK_SYNC_MATCH_TOLERANCE_MINOR",
            file.match_tolerance_minor,
            0,
            0..=1_000_000,
        )?,
        match_tolerance_percent: env.number(
            "FGBUDGET_BANK_SYNC_MATCH_TOLERANCE_PERCENT",
            file.match_tolerance_percent,
            0,
            0..=100,
        )?,
        match_days: env.number("FGBUDGET_BANK_SYNC_MATCH_DAYS", file.match_days, 7, 0..=60)?,
        duplicate_percent: env.number(
            "FGBUDGET_BANK_SYNC_DUPLICATE_PERCENT",
            file.duplicate_percent,
            25,
            0..=100,
        )?,
        duplicate_days: env.number(
            "FGBUDGET_BANK_SYNC_DUPLICATE_DAYS",
            file.duplicate_days,
            10,
            0..=60,
        )?,
        stale_days: env.number("FGBUDGET_BANK_SYNC_STALE_DAYS", file.stale_days, 3, 0..=60)?,
        accounts_cache_secs: env.number(
            "FGBUDGET_BANK_SYNC_ACCOUNTS_CACHE_SECS",
            file.accounts_cache_secs,
            300,
            0..=3600,
        )?,
        max_connections: env.number(
            "FGBUDGET_BANK_SYNC_MAX_CONNECTIONS",
            file.max_connections,
            20,
            1..=100,
        )?,
    })
}
