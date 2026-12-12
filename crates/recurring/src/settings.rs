use fgbudget_recurring_detect::Settings;

/// The `[recurring]` settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecurringSettings {
    /// Off: no route answers, nothing is scanned and the web UI shows no entry.
    pub enabled: bool,
    /// How far back detection and the figures look.
    pub history_days: u32,
    /// How many charges on one cadence make a series (two are enough for yearly ones).
    pub min_occurrences: u32,
    /// How far a charge may be from its cadence's day.
    pub date_drift_days: u32,
    /// How far amounts of one series may differ, and how much more is a price increase.
    pub amount_tolerance_percent: u32,
    /// How long past its date an item may be before it is flagged as missed.
    pub missed_grace_days: u32,
    /// The most suggestions one scan keeps.
    pub max_suggestions: u32,
}

impl Default for RecurringSettings {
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

impl RecurringSettings {
    pub(crate) fn detection(&self) -> Settings {
        Settings {
            min_occurrences: self.min_occurrences,
            date_drift_days: self.date_drift_days,
            amount_tolerance_percent: self.amount_tolerance_percent,
            max_suggestions: self.max_suggestions as usize,
        }
    }
}
