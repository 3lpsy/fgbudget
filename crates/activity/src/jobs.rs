//! The names of the background jobs, as the status page shows them.

/// The declared budgets, reconciled at start.
pub const DECLARED: &str = "declared";
/// The prune of the notices feed, hourly unless the settings say otherwise.
pub const NOTICE_RETENTION: &str = "notice-retention";
/// The worker's pass over every budget file, which runs the three jobs after it.
pub const SCHEDULE: &str = "schedule";
pub const BANK_SYNC: &str = "bank-sync";
pub const INBOX: &str = "inbox";
/// The bank connection a deployment seeds from its settings, once at start.
pub const BANK_SEED: &str = "bank-seed";
/// The worker's daily re-apply of the declared budgets.
pub const DECLARED_DAILY: &str = "declared-daily";
/// The worker's daily delete of old answered inbox items.
pub const RECORD_RETENTION: &str = "record-retention";
/// The worker's snapshots of the data directory.
pub const BACKUP: &str = "backup";
/// Expiring undecided proposals and deleting ended ones and old activity entries, hourly.
pub const PROPOSAL_UPKEEP: &str = "proposal-upkeep";
/// Detection of recurring payments and the move of paid next dates, a step of each budget's
/// run after a bank sync brought rows, on request and once a day.
pub const RECURRING: &str = "recurring";
/// Received mail taken in from its bucket and read, a step of the run of the budget it goes to.
pub const MAIL: &str = "mail";
/// Deleting reference documents past their retention, hourly while reference data is on.
pub const REFERENCE_UPKEEP: &str = "reference-upkeep";
