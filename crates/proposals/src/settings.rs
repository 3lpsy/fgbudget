use chrono::Duration;

/// The `[proposals]` settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProposalSettings {
    pub enabled: bool,
    /// How long a proposal waits before it expires.
    pub expire_after: Duration,
    /// How long an ended proposal is kept.
    pub retention: Duration,
    /// The most proposals that may wait in one budget.
    pub max_pending: u32,
    /// Whether an API key may approve and reject. Off: only a signed-in person does.
    pub api_keys_may_approve: bool,
}

impl Default for ProposalSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            expire_after: Duration::days(14),
            retention: Duration::days(90),
            max_pending: 200,
            api_keys_may_approve: false,
        }
    }
}
