/// Which optional features this server runs: the one list every answer about them is built
/// from. Switches, two thresholds and one name; never an address, a token or a path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Features {
    /// The schedule runs: banks sync, mail comes in and the inbox is kept unasked.
    pub worker: bool,
    pub bank_sync: bool,
    /// A model suggests categories. Off, only the budget's own history does.
    pub categorizer: bool,
    /// The model's name as the settings give it; `None` while the categorizer is off.
    pub model: Option<String>,
    /// Suggestions are applied without asking.
    pub auto_apply: bool,
    /// The confidence (0 to 100) a suggestion applied without asking needs.
    pub auto_confidence: u8,
    /// The confidence from which a suggestion is shown as sure.
    pub sure_confidence: u8,
    /// The worker writes snapshots of the data directory.
    pub backups: bool,
    /// Traces are exported.
    pub tracing: bool,
    /// The web UI is told to monitor itself in the browser.
    pub rum: bool,
    /// Changes may be proposed and wait for a person's approval.
    pub proposals: bool,
    /// Subscriptions and bills are tracked over the budget's schedules.
    pub recurring: bool,
    /// Received mail is matched to transactions or made into them.
    pub mail: bool,
    /// Reference documents give the model context and run jobs that end with proposals.
    pub reference: bool,
    /// The chat that reads a budget and proposes changes.
    pub assistant: bool,
    /// MCP clients may read budgets at `/mcp` and suggest changes as proposals.
    pub mcp: bool,
}

impl Features {
    /// Adds the two switches the bridge services know nothing of.
    #[must_use]
    pub fn observed(mut self, tracing: bool, rum: bool) -> Self {
        self.tracing = tracing;
        self.rum = rum;
        self
    }
}
