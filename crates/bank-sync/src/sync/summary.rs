pub use fgbudget_orm::bank_connection::Status as SyncState;

use super::near::NearMiss;
use super::skips::Skips;
use super::starting::StartingBalance;

/// What one sync of one connection did. A bank that failed is a summary too, with the state
/// the connection was left in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncSummary {
    pub connection_id: String,
    pub file_id: String,
    pub state: SyncState,
    /// Words for a person when the state is not working.
    pub message: Option<String>,
    /// Ids of the transactions added, splits by their parent.
    pub added: Vec<String>,
    /// Existing transactions the bank's rows were merged into.
    pub updated: u32,
    /// Rows the budget already held as the bank reports them.
    pub unchanged: u32,
    /// Rows left out: not posted on a server that imports posted rows only, dated before the
    /// link's start, locked by a reconciliation, dropped by a rule, or refused by the budget.
    pub skipped: u32,
    /// Pairs of bank rows in two accounts that were linked as one transfer.
    pub transfers: u32,
    /// Holds the bank no longer reports and never booked, deleted. The same id reported
    /// again brings one back.
    pub dropped_holds: u32,
    /// Bank rows that look like a hand-entered transaction no pass matched: added ones, and
    /// earlier imports a person entered again by hand since. And added rows that may be one
    /// transfer with a row of another account, where the sync did not link the two itself.
    pub near_misses: Vec<NearMiss>,
    /// The accounts brought to the bank's balance by this sync. Not part of `added`.
    pub starting_balances: Vec<StartingBalance>,
    /// The provider's notices and what could not be imported, cleaned for display.
    pub notices: Vec<String>,
    /// What each linked account's import did, in the links' order.
    pub accounts: Vec<AccountResult>,
    /// The budget accounts whose data at the bridge is older than `stale_days` in this answer.
    pub feeds_behind: Vec<String>,
    /// The distinct codes of the bridge's structured errors, such as `con.auth`.
    pub upstream_codes: Vec<String>,
    /// The host a refused redirect named, when that is why the bank was not read.
    pub refused_host: Option<String>,
    /// Why the account being imported left rows out, until `tally` files it.
    pub(crate) skips: Skips,
}

/// One linked account's share of a sync: its budget account and counts, nothing a row says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountResult {
    pub account_id: String,
    pub added: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub skipped: u32,
    /// `skipped` by reason.
    pub skips: Skips,
    /// False when the bank did not report the account or the budget refused its import.
    pub is_imported: bool,
}

impl SyncSummary {
    pub(crate) fn new(connection_id: &str, file_id: &str) -> Self {
        Self {
            connection_id: connection_id.to_owned(),
            file_id: file_id.to_owned(),
            state: SyncState::Working,
            message: None,
            added: Vec::new(),
            updated: 0,
            unchanged: 0,
            skipped: 0,
            transfers: 0,
            dropped_holds: 0,
            near_misses: Vec::new(),
            starting_balances: Vec::new(),
            notices: Vec::new(),
            accounts: Vec::new(),
            feeds_behind: Vec::new(),
            upstream_codes: Vec::new(),
            refused_host: None,
            skips: Skips::default(),
        }
    }

    fn counts(&self) -> [u32; 4] {
        let added = u32::try_from(self.added.len()).unwrap_or(u32::MAX);
        [added, self.updated, self.unchanged, self.skipped]
    }

    /// Files what one account's import added to the counts since `before`.
    pub(crate) fn tally(&mut self, account_id: &str, before: [u32; 4], is_imported: bool) {
        let now = self.counts();
        let since = |at: usize| now[at].saturating_sub(before[at]);
        self.accounts.push(AccountResult {
            account_id: account_id.to_owned(),
            added: since(0),
            updated: since(1),
            unchanged: since(2),
            skipped: since(3),
            skips: std::mem::take(&mut self.skips),
            is_imported,
        });
    }

    pub(crate) fn mark(&self) -> [u32; 4] {
        self.counts()
    }

    /// Counts rows the account being imported left out.
    pub(crate) fn skip(&mut self, skips: Skips) {
        self.skipped += skips.total();
        self.skips.absorb(skips);
    }

    /// The accounts' results for a log line: `id:added/updated/unchanged/skipped`, then the
    /// skipped rows by reason in brackets, with `!` after one that was not imported.
    pub(crate) fn results(&self) -> String {
        let said = self.accounts.iter().map(|account| {
            let flag = if account.is_imported { "" } else { "!" };
            let why = match account.skips.words() {
                why if why.is_empty() => why,
                why => format!("[{why}]"),
            };
            format!(
                "{}:{}/{}/{}/{}{why}{flag}",
                account.account_id,
                account.added,
                account.updated,
                account.unchanged,
                account.skipped
            )
        });
        said.collect::<Vec<_>>().join(" ")
    }
}

impl SyncSummary {
    /// The one line a sync leaves: info when the bank was read, warn when it was not, with
    /// the words left on the connection as the error. Ids and counts only.
    pub(crate) fn log(&self) {
        let starting_balances = self
            .starting_balances
            .iter()
            .filter(|settled| settled.transaction.is_some())
            .count();
        let (state, results) = (self.state.as_str(), self.results());
        let (added, notices) = (self.added.len(), self.notices.len());
        let upstream_codes = self.upstream_codes.join(" ");
        if self.state == SyncState::Working {
            tracing::info!(
                connection_id = %self.connection_id,
                state,
                added,
                updated = self.updated,
                unchanged = self.unchanged,
                skipped = self.skipped,
                transfers = self.transfers,
                dropped_holds = self.dropped_holds,
                starting_balances,
                notices,
                results,
                upstream_codes,
                "bank sync finished"
            );
        } else {
            tracing::warn!(
                connection_id = %self.connection_id,
                state,
                added,
                updated = self.updated,
                unchanged = self.unchanged,
                skipped = self.skipped,
                transfers = self.transfers,
                dropped_holds = self.dropped_holds,
                starting_balances,
                notices,
                results,
                upstream_codes,
                error = self.message.as_deref().unwrap_or_default(),
                "bank sync failed"
            );
        }
    }
}
