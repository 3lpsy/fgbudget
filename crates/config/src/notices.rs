use serde::Deserialize;

use crate::env::Env;
use crate::{ConfigError, ObserveOverrides};

const DEFAULT_MAX_AGE_DAYS: u32 = 30;
const DEFAULT_MAX_COUNT: u32 = 1_000;
const AGE_LIMIT: u32 = 3_650;
const COUNT_LIMIT: u32 = 100_000;
const DEFAULT_RETENTION_INTERVAL_SECS: u64 = 3_600;

/// The `[notices]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct NoticesFile {
    pub max_age_days: Option<u32>,
    pub max_count: Option<u32>,
    pub retention_interval_secs: Option<u64>,
}

/// How long the notices feed remembers: a notice goes when it is older than `max_age_days`
/// since it was last seen, or when more than `max_count` newer ones exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notices {
    pub max_age_days: u32,
    pub max_count: u32,
    /// How often the feed is pruned to those two bounds.
    pub retention_interval_secs: u64,
}

impl Default for Notices {
    fn default() -> Self {
        Self {
            max_age_days: DEFAULT_MAX_AGE_DAYS,
            max_count: DEFAULT_MAX_COUNT,
            retention_interval_secs: DEFAULT_RETENTION_INTERVAL_SECS,
        }
    }
}

pub(crate) fn resolve(
    args: &ObserveOverrides,
    file: NoticesFile,
    env: &Env,
) -> Result<Notices, ConfigError> {
    let max_age_days = env.choose_or(
        args.notices_max_age_days,
        "FGBUDGET_NOTICES_MAX_AGE_DAYS",
        file.max_age_days,
        DEFAULT_MAX_AGE_DAYS,
    )?;
    let max_count = env.choose_or(
        args.notices_max_count,
        "FGBUDGET_NOTICES_MAX_COUNT",
        file.max_count,
        DEFAULT_MAX_COUNT,
    )?;
    if !(1..=AGE_LIMIT).contains(&max_age_days) {
        return Err(ConfigError::new("notices.max_age_days must be 1 to 3650"));
    }
    if !(1..=COUNT_LIMIT).contains(&max_count) {
        return Err(ConfigError::new("notices.max_count must be 1 to 100000"));
    }
    Ok(Notices {
        max_age_days,
        max_count,
        retention_interval_secs: env.number(
            "FGBUDGET_NOTICES_RETENTION_INTERVAL_SECS",
            file.retention_interval_secs,
            DEFAULT_RETENTION_INTERVAL_SECS,
            60..=86_400,
        )?,
    })
}
