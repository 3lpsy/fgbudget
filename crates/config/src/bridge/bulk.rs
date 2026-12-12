use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// How many rows one bulk request takes unless the settings say otherwise.
pub const DEFAULT_BULK_MAX_ITEMS: u32 = 500;

/// The `[bulk]` settings: how much one bulk request of the API may change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulkConfig {
    /// The most transactions or inbox items one bulk request names or matches.
    pub max_items: u32,
}

/// The `[bulk]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct BulkFile {
    pub max_items: Option<u32>,
}

pub(crate) fn resolve(file: BulkFile, env: &Env) -> Result<BulkConfig, ConfigError> {
    Ok(BulkConfig {
        max_items: env.number(
            "FGBUDGET_BULK_MAX_ITEMS",
            file.max_items,
            DEFAULT_BULK_MAX_ITEMS,
            1..=5000,
        )?,
    })
}
