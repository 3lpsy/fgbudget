use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[reference]` settings: text a person supplies, used as model context or in a job
/// that ends with proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReferenceConfig {
    /// Off: the reads answer empty, the writes are refused, no question carries context.
    pub enabled: bool,
    pub pdf_enabled: bool,
    /// The most documents one budget keeps.
    pub max_documents: u32,
    /// The longest text a document may have; a longer one is refused, never cut.
    pub max_document_chars: u32,
    /// The most reference characters one model question carries; 0 sends none.
    pub context_chars: u32,
    /// A document kept until a day shows as expiring this many days before it.
    pub expiring_days: u32,
    /// Days a stale or done document is kept before it is deleted with its jobs.
    pub retention_days: u32,
    /// Days either side of an entry's date a job looks for its transaction.
    pub job_match_days: u32,
    /// The most transactions one job may look at.
    pub job_max_transactions: u32,
    /// The confidence, 1 to 100, a model's category needs to be proposed by a job.
    pub job_min_confidence: u32,
}

impl Default for ReferenceConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            pdf_enabled: false,
            max_documents: 50,
            max_document_chars: 100_000,
            context_chars: 1_500,
            expiring_days: 3,
            retention_days: 30,
            job_match_days: 7,
            job_max_transactions: 500,
            job_min_confidence: 60,
        }
    }
}

/// The `[reference]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ReferenceFile {
    pub enabled: Option<bool>,
    pub pdf_enabled: Option<bool>,
    pub max_documents: Option<u32>,
    pub max_document_chars: Option<u32>,
    pub context_chars: Option<u32>,
    pub expiring_days: Option<u32>,
    pub retention_days: Option<u32>,
    pub job_match_days: Option<u32>,
    pub job_max_transactions: Option<u32>,
    pub job_min_confidence: Option<u32>,
}

// Every key is read whether or not the feature is on, so a typo in one is caught either way.
pub(crate) fn resolve(file: ReferenceFile, env: &Env) -> Result<ReferenceConfig, ConfigError> {
    let defaults = ReferenceConfig::default();
    let number = |key, value, default, range| env.number(key, value, default, range);
    Ok(ReferenceConfig {
        pdf_enabled: env.setting("FGBUDGET_REFERENCE_PDF_ENABLED", file.pdf_enabled, false)?,
        enabled: env.setting("FGBUDGET_REFERENCE_ENABLED", file.enabled, false)?,
        max_documents: number(
            "FGBUDGET_REFERENCE_MAX_DOCUMENTS",
            file.max_documents,
            defaults.max_documents,
            1..=500,
        )?,
        max_document_chars: number(
            "FGBUDGET_REFERENCE_MAX_DOCUMENT_CHARS",
            file.max_document_chars,
            defaults.max_document_chars,
            1_000..=1_000_000,
        )?,
        context_chars: number(
            "FGBUDGET_REFERENCE_CONTEXT_CHARS",
            file.context_chars,
            defaults.context_chars,
            0..=8_000,
        )?,
        expiring_days: number(
            "FGBUDGET_REFERENCE_EXPIRING_DAYS",
            file.expiring_days,
            defaults.expiring_days,
            0..=30,
        )?,
        retention_days: number(
            "FGBUDGET_REFERENCE_RETENTION_DAYS",
            file.retention_days,
            defaults.retention_days,
            1..=3650,
        )?,
        job_match_days: number(
            "FGBUDGET_REFERENCE_JOB_MATCH_DAYS",
            file.job_match_days,
            defaults.job_match_days,
            0..=60,
        )?,
        job_max_transactions: number(
            "FGBUDGET_REFERENCE_JOB_MAX_TRANSACTIONS",
            file.job_max_transactions,
            defaults.job_max_transactions,
            1..=5_000,
        )?,
        job_min_confidence: number(
            "FGBUDGET_REFERENCE_JOB_MIN_CONFIDENCE",
            file.job_min_confidence,
            defaults.job_min_confidence,
            1..=100,
        )?,
    })
}
