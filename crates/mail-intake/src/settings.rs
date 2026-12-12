use fgbudget_receipts::matching::MatchSettings;
use fgbudget_receipts::message::MessageLimits;
use fgbudget_writes::Tz;

/// How received mail is matched, kept and paced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailSettings {
    /// Days either side of a message's date a transaction is looked for.
    pub match_window_days: u32,
    /// How far above the amount a transaction may be, in percent: a tip added later.
    pub match_tolerance_percent: u32,
    pub matching: MatchSettings,
    /// Days a message's text and attachments are kept.
    pub retention_days: u32,
    /// Failed model readings, while the model answers, after which a message waits.
    pub max_attempts: u32,
    /// The most messages one run takes from the store, and the most it reads again.
    pub max_per_run: u32,
    pub limits: MessageLimits,
    /// The zone the day a message arrived is taken in.
    pub timezone: Tz,
    pub analysis: AnalysisSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnalysisSettings {
    pub model: Option<String>,
    pub thinking: bool,
    pub categorization_enabled: bool,
    pub auto_apply: bool,
    pub auto_confidence: u8,
    pub max_tokens: u32,
    pub max_input_chars: usize,
    pub reply_retries: u32,
    pub max_retries: u32,
}

impl MailSettings {
    pub fn new(match_window_days: u32, match_tolerance_percent: u32) -> Result<Self, &'static str> {
        let matching = MatchSettings::new(match_window_days, match_tolerance_percent)
            .map_err(|_| "mail matching takes 0 to 60 days and 0 to 100 percent")?;
        Ok(Self {
            match_window_days,
            match_tolerance_percent,
            matching,
            retention_days: 90,
            max_attempts: 5,
            max_per_run: 50,
            limits: MessageLimits::default(),
            timezone: Tz::UTC,
            analysis: AnalysisSettings::default(),
        })
    }
}
