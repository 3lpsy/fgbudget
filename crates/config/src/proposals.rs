use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[proposals]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ProposalsFile {
    pub enabled: Option<bool>,
    pub expire_days: Option<u32>,
    pub retention_days: Option<u32>,
    pub max_pending: Option<u32>,
    pub api_keys_may_approve: Option<bool>,
}

/// The `[proposals]` settings: changes that wait for a person's approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Proposals {
    /// Off: nothing can be proposed, and the web UI shows no proposals.
    pub enabled: bool,
    /// A proposal nobody decided expires after this many days.
    pub expire_days: u32,
    /// An ended proposal is deleted this many days after it was made.
    pub retention_days: u32,
    /// The most proposals that may wait in one budget.
    pub max_pending: u32,
    /// Lets an API key approve and reject. Off: only a signed-in person does.
    pub api_keys_may_approve: bool,
}

impl Default for Proposals {
    fn default() -> Self {
        Self {
            enabled: false,
            expire_days: 14,
            retention_days: 90,
            max_pending: 200,
            api_keys_may_approve: false,
        }
    }
}

/// The `[activity_log]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ActivityLogFile {
    pub retention_days: Option<u32>,
}

/// The `[activity_log]` settings: how long the record of what features did is kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActivityLog {
    pub retention_days: u32,
}

impl Default for ActivityLog {
    fn default() -> Self {
        Self {
            retention_days: 400,
        }
    }
}

// Every key is read whether or not the feature is on, so a typo in one is caught either way.
pub(crate) fn resolve(file: ProposalsFile, env: &Env) -> Result<Proposals, ConfigError> {
    let defaults = Proposals::default();
    Ok(Proposals {
        enabled: env.setting("FGBUDGET_PROPOSALS_ENABLED", file.enabled, false)?,
        expire_days: env.number(
            "FGBUDGET_PROPOSALS_EXPIRE_DAYS",
            file.expire_days,
            defaults.expire_days,
            1..=365,
        )?,
        retention_days: env.number(
            "FGBUDGET_PROPOSALS_RETENTION_DAYS",
            file.retention_days,
            defaults.retention_days,
            1..=3650,
        )?,
        max_pending: env.number(
            "FGBUDGET_PROPOSALS_MAX_PENDING",
            file.max_pending,
            defaults.max_pending,
            1..=5000,
        )?,
        api_keys_may_approve: env.setting(
            "FGBUDGET_PROPOSALS_API_KEYS_MAY_APPROVE",
            file.api_keys_may_approve,
            false,
        )?,
    })
}

pub(crate) fn resolve_activity_log(
    file: ActivityLogFile,
    env: &Env,
) -> Result<ActivityLog, ConfigError> {
    Ok(ActivityLog {
        retention_days: env.number(
            "FGBUDGET_ACTIVITY_LOG_RETENTION_DAYS",
            file.retention_days,
            ActivityLog::default().retention_days,
            1..=3650,
        )?,
    })
}
