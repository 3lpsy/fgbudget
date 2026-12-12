use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[recurring]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RecurringFile {
    pub enabled: Option<bool>,
    pub history_days: Option<u32>,
    pub min_occurrences: Option<u32>,
    pub date_drift_days: Option<u32>,
    pub amount_tolerance_percent: Option<u32>,
    pub missed_grace_days: Option<u32>,
    pub max_suggestions: Option<u32>,
}

/// The `[recurring]` settings: subscriptions and bills over the budget's schedules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recurring {
    /// Off: the reads answer empty, the writes are refused, nothing is scanned, no entry shows.
    pub enabled: bool,
    /// How many days of history detection and the figures look at.
    pub history_days: u32,
    /// How many charges on one cadence make a series; two always do for yearly ones.
    pub min_occurrences: u32,
    /// How many days a charge may be from its cadence's day.
    pub date_drift_days: u32,
    /// How far the amounts of one series may differ; more is a price change.
    pub amount_tolerance_percent: u32,
    /// How many days past its date an item may be before it is flagged as missed.
    pub missed_grace_days: u32,
    /// The most suggestions one scan keeps.
    pub max_suggestions: u32,
}

impl Default for Recurring {
    fn default() -> Self {
        Self {
            enabled: false,
            history_days: 800,
            min_occurrences: 3,
            date_drift_days: 4,
            amount_tolerance_percent: 15,
            missed_grace_days: 5,
            max_suggestions: 100,
        }
    }
}

// Every key is read whether or not the feature is on, so a typo in one is caught either way.
pub(crate) fn resolve(file: RecurringFile, env: &Env) -> Result<Recurring, ConfigError> {
    let defaults = Recurring::default();
    Ok(Recurring {
        enabled: env.setting("FGBUDGET_RECURRING_ENABLED", file.enabled, false)?,
        history_days: env.number(
            "FGBUDGET_RECURRING_HISTORY_DAYS",
            file.history_days,
            defaults.history_days,
            90..=3650,
        )?,
        min_occurrences: env.number(
            "FGBUDGET_RECURRING_MIN_OCCURRENCES",
            file.min_occurrences,
            defaults.min_occurrences,
            2..=12,
        )?,
        date_drift_days: env.number(
            "FGBUDGET_RECURRING_DATE_DRIFT_DAYS",
            file.date_drift_days,
            defaults.date_drift_days,
            0..=10,
        )?,
        amount_tolerance_percent: env.number(
            "FGBUDGET_RECURRING_AMOUNT_TOLERANCE_PERCENT",
            file.amount_tolerance_percent,
            defaults.amount_tolerance_percent,
            0..=100,
        )?,
        missed_grace_days: env.number(
            "FGBUDGET_RECURRING_MISSED_GRACE_DAYS",
            file.missed_grace_days,
            defaults.missed_grace_days,
            0..=60,
        )?,
        max_suggestions: env.number(
            "FGBUDGET_RECURRING_MAX_SUGGESTIONS",
            file.max_suggestions,
            defaults.max_suggestions,
            1..=1000,
        )?,
    })
}
