//! Every notice code. A code is stable: the UI and people's habits key on it.

/// A worker pass over the budget files stopped before it finished.
pub const WORKER_PASS_FAILED: &str = "worker-pass-failed";
/// The worker could not bring one budget's inbox up to date.
pub const INBOX_REFRESH_FAILED: &str = "inbox-refresh-failed";
/// Fetching one budget's bank transactions failed.
pub const BANK_SYNC_FAILED: &str = "bank-sync-failed";
/// The bank connection a deployment seeds from its settings could not be set up.
pub const BANK_SEED_FAILED: &str = "bank-seed-failed";
/// A declared budget could not be reconciled.
pub const DECLARED_RECONCILE_FAILED: &str = "declared-reconcile-failed";
/// A budget's live copy was unusable and was rebuilt from its blob and log.
pub const LIVE_COPY_REBUILT: &str = "live-copy-rebuilt";
/// The daily delete of old answered inbox items failed.
pub const RECORD_PRUNE_FAILED: &str = "record-prune-failed";
/// A snapshot of the data directory could not be written.
pub const BACKUP_FAILED: &str = "backup-failed";
/// A snapshot was written, but one budget in it could not be packed with its latest changes.
pub const BACKUP_BUDGET_NOT_PACKED: &str = "backup-budget-not-packed";
/// A bank was not asked because its connection used its day of requests to the bridge.
pub const BANK_REQUEST_LIMIT: &str = "bank-request-limit";
/// A bank refuses a connection until someone links the bank again. Standing: it goes when no
/// connection of the budget is in that state.
pub const BANK_NEEDS_RECONNECT: &str = "bank-needs-reconnect";
/// A bank connection stopped answering. Standing, like the one above.
pub const BANK_CONNECTION_FAILED: &str = "bank-connection-failed";
/// A bank connection failed because its bridge sent the read to a host the redirect rule does
/// not allow; the detail names the host. Standing, in place of the one above.
pub const BANK_REDIRECT_REFUSED: &str = "bank-redirect-refused";
/// The data a bank's accounts are read from has not been refreshed for days, so their new
/// transactions are late; `detail.account_ids` names them. Standing: it goes when none is.
pub const BANK_FEED_BEHIND: &str = "bank-feed-behind";
/// The bridge refused the configured setup token. Standing until the budget has a connection.
pub const BANK_SETUP_TOKEN_REFUSED: &str = "bank-setup-token-refused";
/// The model that suggests categories did not answer, or not usably. Goes when it answers.
pub const CATEGORIZER_NOT_ANSWERING: &str = "categorizer-not-answering";
/// The declared budgets break a rule; the detail lists each file and field.
pub const DECLARED_INVALID: &str = "declared-invalid";
/// Declared rows of a budget are not applied: a person deleted them, or a name or a group is
/// taken or gone. Standing: filed when the rows change, gone when none is left.
pub const DECLARED_ROWS_HELD: &str = "declared-rows-held";

/// Detection found recurring payments that wait for a person. Standing until none waits.
pub const RECURRING_FOUND: &str = "recurring-found";
/// A recurring payment cost more than the time before.
pub const RECURRING_PRICE_UP: &str = "recurring-price-up";
/// A recurring payment was charged twice in one cycle.
pub const RECURRING_CHARGED_TWICE: &str = "recurring-charged-twice";
/// A recurring payment's date passed with no charge.
pub const RECURRING_MISSED: &str = "recurring-missed";
/// The worker could not run one budget's recurring pass.
pub const RECURRING_CHECK_FAILED: &str = "recurring-check-failed";
/// The worker could not take in or read one budget's received mail.
pub const MAIL_INTAKE_FAILED: &str = "mail-intake-failed";
/// Received mail has no budget to go to: several budgets and no `[mail] budget_file`. For the
/// admins; standing until one is chosen.
pub const MAIL_NO_BUDGET: &str = "mail-no-budget";
/// A stored category or group has the name of the Uncategorized pseudo category: another app
/// wrote it. Filed once per budget; a person renames it.
pub const RESERVED_CATEGORY_NAME: &str = "reserved-category-name";

/// All of them, for the test that keeps them well formed and distinct.
pub const ALL: &[&str] = &[
    WORKER_PASS_FAILED,
    INBOX_REFRESH_FAILED,
    BANK_SYNC_FAILED,
    BANK_SEED_FAILED,
    DECLARED_RECONCILE_FAILED,
    LIVE_COPY_REBUILT,
    RECORD_PRUNE_FAILED,
    BACKUP_FAILED,
    BACKUP_BUDGET_NOT_PACKED,
    BANK_REQUEST_LIMIT,
    BANK_NEEDS_RECONNECT,
    BANK_CONNECTION_FAILED,
    BANK_REDIRECT_REFUSED,
    BANK_SETUP_TOKEN_REFUSED,
    CATEGORIZER_NOT_ANSWERING,
    DECLARED_INVALID,
    DECLARED_ROWS_HELD,
    RECURRING_FOUND,
    RECURRING_PRICE_UP,
    RECURRING_CHARGED_TWICE,
    RECURRING_MISSED,
    RECURRING_CHECK_FAILED,
    MAIL_INTAKE_FAILED,
    MAIL_NO_BUDGET,
    RESERVED_CATEGORY_NAME,
];
