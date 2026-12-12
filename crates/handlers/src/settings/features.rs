use fgbudget_activity::Features;
use fgbudget_wire::FeaturesData;

use crate::AppState;

/// What the server has switched on. Every answer about a switch comes through here: the
/// worker says what it runs, the observing settings say the rest, and a server built without
/// the bridge services has all of the worker's off.
pub fn features(state: &AppState) -> Features {
    let bridge = state.bridge.as_ref().map(|worker| worker.features());
    let observe = &state.observe;
    let observed = bridge
        .unwrap_or_default()
        .observed(observe.tracing_enabled, observe.rum.is_some());
    Features {
        proposals: state.proposals.settings().enabled,
        recurring: state.recurring.settings.enabled,
        assistant: state.assistant.is_some(),
        mcp: state.mcp.settings.enabled,
        ..observed
    }
}

/// The switches alone: what the public `about` may say.
pub(crate) fn features_data(features: &Features) -> FeaturesData {
    FeaturesData {
        worker: features.worker,
        bank_sync: features.bank_sync,
        categorizer: features.categorizer,
        auto_apply: features.auto_apply,
        receipts: false,
        backups: features.backups,
        tracing: features.tracing,
        rum: features.rum,
        proposals: features.proposals,
        recurring: features.recurring,
        mail: features.mail,
        reference: features.reference,
        assistant: features.assistant,
        mcp: features.mcp,
    }
}
