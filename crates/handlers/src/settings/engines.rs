use fgbudget_wire::{ProposalSettingsData, RecurringSettingsData};
use fgbudget_wire_meta::ResponseData;

use crate::AppState;

pub fn proposals(state: &AppState) -> ResponseData<ProposalSettingsData> {
    let settings = state.proposals.settings();
    ResponseData::from_data(ProposalSettingsData {
        enabled: settings.enabled,
        expire_days: settings.expire_after.num_days(),
        retention_days: settings.retention.num_days(),
        max_pending: settings.max_pending,
        api_keys_may_approve: settings.api_keys_may_approve,
    })
}

pub fn recurring(state: &AppState) -> ResponseData<RecurringSettingsData> {
    let settings = &state.recurring.settings;
    ResponseData::from_data(RecurringSettingsData {
        enabled: settings.enabled,
        history_days: settings.history_days,
        min_occurrences: settings.min_occurrences,
        date_drift_days: settings.date_drift_days,
        amount_tolerance_percent: settings.amount_tolerance_percent,
        missed_grace_days: settings.missed_grace_days,
        max_suggestions: settings.max_suggestions,
    })
}
