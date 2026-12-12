use fgbudget_config::Config;
use fgbudget_handlers::RecurringSettings;

/// The `[recurring]` settings as the recurring pass and the handlers read them.
pub(crate) fn settings(config: &Config) -> RecurringSettings {
    let recurring = config.recurring;
    RecurringSettings {
        enabled: recurring.enabled,
        history_days: recurring.history_days,
        min_occurrences: recurring.min_occurrences,
        date_drift_days: recurring.date_drift_days,
        amount_tolerance_percent: recurring.amount_tolerance_percent,
        missed_grace_days: recurring.missed_grace_days,
        max_suggestions: recurring.max_suggestions,
    }
}
