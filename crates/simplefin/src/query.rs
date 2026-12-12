use crate::{InputError, Limits};

const DAY_SECONDS: i64 = 86_400;
const MAX_ACCOUNT_FILTERS: usize = 50;
const MAX_ACCOUNT_ID_CHARS: usize = 256;

/// Transactions on or after `start` and before `end`, both Unix seconds, as the protocol
/// defines `start-date` (inclusive) and `end-date` (exclusive).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateRange {
    start: i64,
    end: i64,
}

impl DateRange {
    pub fn new(start: i64, end: i64) -> Result<Self, InputError> {
        if start < 0 || end <= start {
            return Err(InputError::DateRange);
        }
        Ok(Self { start, end })
    }

    pub fn start(self) -> i64 {
        self.start
    }

    pub fn end(self) -> i64 {
        self.end
    }

    /// Consecutive windows no longer than the limit, oldest first. They share no instant and
    /// leave no gap, because `end-date` is exclusive.
    pub(crate) fn windows(self, limits: &Limits) -> Result<Vec<Self>, InputError> {
        let span = i64::from(limits.max_range_days) * DAY_SECONDS;
        let needed = (self.end - self.start)
            .unsigned_abs()
            .div_ceil(span.unsigned_abs());
        if needed > u64::from(limits.max_windows) {
            return Err(InputError::RangeTooLong {
                needed,
                max: limits.max_windows,
            });
        }
        let mut windows = Vec::new();
        let mut start = self.start;
        while start < self.end {
            let end = start.saturating_add(span).min(self.end);
            windows.push(Self { start, end });
            start = end;
        }
        Ok(windows)
    }
}

/// The `version` parameter. Left out, the server chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolVersion {
    V1,
    V2,
}

impl ProtocolVersion {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "1",
            Self::V2 => "2",
        }
    }
}

/// One `/accounts` read. Without a range the server picks its own default span.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountsQuery {
    pub(crate) range: Option<DateRange>,
    pub(crate) is_pending_included: bool,
    pub(crate) is_balances_only: bool,
    pub(crate) accounts: Vec<String>,
    pub(crate) version: Option<ProtocolVersion>,
}

impl AccountsQuery {
    /// Accounts with the transactions of the server's default span.
    pub fn recent() -> Self {
        Self::default()
    }

    /// Accounts with the transactions of `range`, split into as many requests as it needs.
    pub fn transactions(range: DateRange) -> Self {
        Self {
            range: Some(range),
            ..Self::default()
        }
    }

    /// Accounts and balances with no transaction data: `balances-only=1`.
    pub fn balances() -> Self {
        Self {
            is_balances_only: true,
            ..Self::default()
        }
    }

    /// `pending=1`: include transactions that have not posted, where the server has them.
    pub fn with_pending(mut self, is_included: bool) -> Self {
        self.is_pending_included = is_included;
        self
    }

    pub fn with_version(mut self, version: ProtocolVersion) -> Self {
        self.version = Some(version);
        self
    }

    /// Restricts the read to these account ids, one `account` parameter each.
    pub fn with_accounts<I, S>(mut self, ids: I) -> Result<Self, InputError>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let accounts: Vec<String> = ids.into_iter().map(Into::into).collect();
        if accounts.len() > MAX_ACCOUNT_FILTERS {
            return Err(InputError::TooManyAccounts(MAX_ACCOUNT_FILTERS));
        }
        if !accounts.iter().all(|id| is_account_id(id)) {
            return Err(InputError::AccountId);
        }
        self.accounts = accounts;
        Ok(self)
    }

    /// The range this read asks for, when it names one.
    pub fn range(&self) -> Option<DateRange> {
        self.range
    }

    /// Whether `pending=1` is sent.
    pub fn is_pending_included(&self) -> bool {
        self.is_pending_included
    }

    /// How many `account` filters are sent; 0 asks for every account.
    pub fn account_count(&self) -> usize {
        self.accounts.len()
    }

    /// The `version` sent, for a log line: `1`, `2`, or `default` when the server chooses.
    pub fn version_words(&self) -> &'static str {
        self.version.map_or("default", ProtocolVersion::as_str)
    }

    /// The date window of each request this read makes: one without dates, or the range split.
    pub(crate) fn windows(&self, limits: &Limits) -> Result<Vec<Option<DateRange>>, InputError> {
        match self.range {
            // A balance has no date range, so there is nothing to split.
            Some(range) if !self.is_balances_only => {
                Ok(range.windows(limits)?.into_iter().map(Some).collect())
            }
            _ => Ok(vec![None]),
        }
    }

    /// The query string of one request, in the protocol's parameter names.
    pub(crate) fn pairs(&self, window: Option<DateRange>) -> Vec<(&'static str, String)> {
        let mut pairs = Vec::new();
        if self.is_balances_only {
            pairs.push(("balances-only", "1".to_owned()));
        } else {
            if let Some(window) = window {
                pairs.push(("start-date", window.start.to_string()));
                pairs.push(("end-date", window.end.to_string()));
            }
            if self.is_pending_included {
                pairs.push(("pending", "1".to_owned()));
            }
        }
        pairs.extend(self.accounts.iter().map(|id| ("account", id.clone())));
        if let Some(version) = self.version {
            pairs.push(("version", version.as_str().to_owned()));
        }
        pairs
    }
}

fn is_account_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MAX_ACCOUNT_ID_CHARS
        && !id.chars().any(char::is_control)
}
