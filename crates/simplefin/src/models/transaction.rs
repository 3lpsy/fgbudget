use serde::Deserialize;
use serde_json::{Map, Value};

use crate::Decimal;

/// One transaction of an account. Timestamps are Unix seconds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Transaction {
    /// Unique within its account, never reused there.
    pub id: String,
    /// When it posted; may be `0` while pending.
    pub posted: i64,
    /// Positive is money into the account.
    pub amount: Decimal,
    pub description: String,
    #[serde(default)]
    pub transacted_at: Option<i64>,
    #[serde(default)]
    pub pending: Option<bool>,
    /// unverified: not in the specification; the SimpleFIN Bridge sends it and upstream reads it.
    #[serde(default)]
    pub payee: Option<String>,
    /// unverified: not in the specification; the SimpleFIN Bridge sends it.
    #[serde(default)]
    pub memo: Option<String>,
    #[serde(default)]
    pub extra: Option<Map<String, Value>>,
}

impl Transaction {
    /// The server's flag when it sent one; without it, a transaction with no posting time.
    pub fn is_pending(&self) -> bool {
        self.pending.unwrap_or(self.posted == 0)
    }
}
