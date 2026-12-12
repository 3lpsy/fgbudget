/// How a file import spells the payee name it creates a payee from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PayeeNames {
    /// Upstream's default: `title-case`.
    #[default]
    TitleCase,
    Original,
}

/// fgbudget's own pass, after upstream's three: pair a bank row with a transaction typed in by
/// hand whose amount is close but not equal. Off unless `Options::manual_match` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManualMatch {
    /// The largest difference in minor units. 0 is exact.
    pub tolerance_minor: i64,
    /// The largest difference as hundredths of a percent of the bank's amount. 0 is exact.
    pub tolerance_bps: u32,
    /// How many days either side of the bank's date.
    pub days: u32,
}

impl Default for ManualMatch {
    fn default() -> Self {
        Self {
            tolerance_minor: 0,
            tolerance_bps: 0,
            days: 7,
        }
    }
}

/// fgbudget's own pass, last: a booked bank row settles a hold the bank no longer reports,
/// booked under another id. Off unless `Options::held_match` is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldMatch {
    /// The largest difference between the hold and its booking, as hundredths of a percent
    /// of the booked amount, when the bank's text is alike. An equal amount needs no text.
    pub tolerance_bps: u32,
    /// How many days either side of the booking's date.
    pub days: u32,
}

/// Upstream's `ReconcileTransactionsOptions`, with its defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// Never pair two transactions that both carry an imported id.
    pub strict_id_checking: bool,
    /// The account's `sync-reimport-deleted-<account>` preference: an imported id that only a
    /// deleted transaction carries is imported again.
    pub reimport_deleted: bool,
    /// `cleared` for a new transaction that does not say.
    pub default_cleared: bool,
    /// Move a matched transaction to the incoming date.
    pub update_dates: bool,
    pub manual_match: Option<ManualMatch>,
    /// A generated transfer peer accepts a unique, exact bank match within this many days.
    pub transfer_days: Option<u32>,
    /// fgbudget's own, off upstream: a transaction imported uncleared (pending at the bank)
    /// takes the amount of the booked row that carries its imported id.
    pub settle_pending: bool,
    pub held_match: Option<HeldMatch>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            strict_id_checking: true,
            reimport_deleted: true,
            default_cleared: true,
            update_dates: false,
            manual_match: None,
            transfer_days: None,
            settle_pending: false,
            held_match: None,
        }
    }
}

/// The two preferences bank sync reads for an account, with upstream's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BankOptions {
    /// `sync-import-pending-<account>`: keep rows the bank has not booked yet.
    pub import_pending: bool,
    /// `sync-import-notes-<account>`: keep the bank's notes.
    pub import_notes: bool,
}

impl Default for BankOptions {
    fn default() -> Self {
        Self {
            import_pending: true,
            import_notes: true,
        }
    }
}
