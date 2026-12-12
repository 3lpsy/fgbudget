use fgbudget_writes::Tz;

/// The `[reference]` settings as the service uses them, with the zone of "today".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReferenceSettings {
    pub pdf_enabled: bool,
    pub max_documents: u32,
    pub max_document_chars: u32,
    pub context_chars: u32,
    pub expiring_days: u32,
    pub retention_days: u32,
    pub job_match_days: u32,
    pub job_max_transactions: u32,
    /// 1 to 100.
    pub job_min_confidence: u8,
    pub timezone: Tz,
    pub dates: fgbudget_reference::NumericDates,
}

impl Default for ReferenceSettings {
    fn default() -> Self {
        Self {
            pdf_enabled: false,
            max_documents: 50,
            max_document_chars: 100_000,
            context_chars: 1_500,
            expiring_days: 3,
            retention_days: 30,
            job_match_days: 7,
            job_max_transactions: 500,
            job_min_confidence: 60,
            timezone: Tz::UTC,
            dates: Default::default(),
        }
    }
}
