use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[inbox]` settings: how sure a suggestion must be, and whether any is applied unasked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InboxConfig {
    /// A suggestion at or above this confidence (0 to 100) is shown as sure and can be
    /// accepted in one tap or in a batch.
    pub sure_confidence: u8,
    /// Apply a suggestion without asking. Off: every suggestion waits for a person.
    pub auto_apply: bool,
    /// The confidence a suggestion applied without asking needs.
    pub auto_confidence: u8,
    /// The most uncategorized transactions one run looks at per budget.
    pub max_per_run: u32,
}

/// The `[inbox]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct InboxFile {
    pub sure_confidence: Option<u8>,
    pub auto_apply: Option<bool>,
    pub auto_confidence: Option<u8>,
    pub max_per_run: Option<u32>,
}

pub(crate) fn resolve(file: InboxFile, env: &Env) -> Result<InboxConfig, ConfigError> {
    let inbox = InboxConfig {
        sure_confidence: env.number(
            "FGBUDGET_INBOX_SURE_CONFIDENCE",
            file.sure_confidence,
            80,
            0..=100,
        )?,
        auto_apply: env.setting("FGBUDGET_INBOX_AUTO_APPLY", file.auto_apply, false)?,
        auto_confidence: env.number(
            "FGBUDGET_INBOX_AUTO_CONFIDENCE",
            file.auto_confidence,
            90,
            0..=100,
        )?,
        max_per_run: env.number("FGBUDGET_INBOX_MAX_PER_RUN", file.max_per_run, 50, 1..=500)?,
    };
    if inbox.auto_confidence < inbox.sure_confidence {
        return Err(ConfigError::new(
            "FGBUDGET_INBOX_AUTO_CONFIDENCE must not be below FGBUDGET_INBOX_SURE_CONFIDENCE",
        ));
    }
    Ok(inbox)
}
