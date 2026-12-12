use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[merge]` settings: which transactions are offered as the same purchase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeConfig {
    /// A candidate's amount may differ from the transaction's by at most this many percent
    /// (a tip, a hold that settled higher). 0 offers equal amounts only.
    pub amount_tolerance_percent: u32,
    /// A candidate lies at most this many days before or after the transaction.
    pub window_days: u32,
}

/// The `[merge]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct MergeFile {
    pub amount_tolerance_percent: Option<u32>,
    pub window_days: Option<u32>,
}

pub(crate) fn resolve(file: MergeFile, env: &Env) -> Result<MergeConfig, ConfigError> {
    Ok(MergeConfig {
        amount_tolerance_percent: env.number(
            "FGBUDGET_MERGE_AMOUNT_TOLERANCE_PERCENT",
            file.amount_tolerance_percent,
            20,
            0..=100,
        )?,
        window_days: env.number("FGBUDGET_MERGE_WINDOW_DAYS", file.window_days, 5, 0..=60)?,
    })
}
