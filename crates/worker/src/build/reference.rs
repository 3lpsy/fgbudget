use std::sync::Arc;

use fgbudget_config::Config;
use fgbudget_inbox::Inbox;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_reference::{ContextSettings, ContextSource};
use fgbudget_reference_jobs::{ReferenceJobs, ReferenceSettings};

/// Where the inbox's questions find passages: only while reference data is on and
/// `context_chars` is above 0.
pub(crate) fn context(config: &Config, db: &DbConnection) -> Option<ContextSource> {
    let reference = &config.bridge.reference;
    let settings = ContextSettings {
        context_chars: reference.context_chars,
        expiring_days: reference.expiring_days,
        dates: fgbudget_reference::NumericDates::from_actual(&config.locale.date_format),
    };
    reference
        .enabled
        .then(|| ContextSource::new(db.clone(), settings))
        .flatten()
}

/// The documents' settings and the jobs, when `[reference] enabled`. Jobs ask the model
/// through the inbox, so they share its categorizer and checks.
pub(crate) fn reference(
    config: &Config,
    db: &DbConnection,
    budgets: &Arc<Registry>,
    inbox: &Arc<Inbox>,
) -> Option<Arc<ReferenceJobs>> {
    let reference = &config.bridge.reference;
    let settings = ReferenceSettings {
        pdf_enabled: reference.pdf_enabled,
        max_documents: reference.max_documents,
        max_document_chars: reference.max_document_chars,
        context_chars: reference.context_chars,
        expiring_days: reference.expiring_days,
        dates: fgbudget_reference::NumericDates::from_actual(&config.locale.date_format),
        retention_days: reference.retention_days,
        job_match_days: reference.job_match_days,
        job_max_transactions: reference.job_max_transactions,
        job_min_confidence: u8::try_from(reference.job_min_confidence).unwrap_or(100),
        timezone: config.timezone,
    };
    reference.enabled.then(|| {
        let jobs = ReferenceJobs::new(db.clone(), Arc::clone(budgets), Arc::clone(inbox), settings);
        Arc::new(jobs)
    })
}
