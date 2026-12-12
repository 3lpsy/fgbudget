use serde::Deserialize;
use serde_json::{Map, Value};

use super::Transaction;
use crate::Decimal;

/// One account and the transactions the request asked for.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Account {
    /// Unique within its connection (version 2) or its organization (version 1).
    pub id: String,
    pub name: String,
    /// An ISO 4217 code, or the URL of a custom currency.
    pub currency: String,
    pub balance: Decimal,
    #[serde(rename = "available-balance", default)]
    pub available_balance: Option<Decimal>,
    /// When the balances became what they are, Unix seconds.
    #[serde(rename = "balance-date")]
    pub balance_date: i64,
    #[serde(default)]
    pub transactions: Vec<Transaction>,
    #[serde(default)]
    pub extra: Option<Map<String, Value>>,
    /// Version 1 only.
    #[serde(default)]
    pub org: Option<Organization>,
    /// Version 2 only: the `Connection` this account came through.
    #[serde(default)]
    pub conn_id: Option<String>,
}

/// Version 1's institution. The specification requires `sfin-url` and one of `domain` and
/// `name`; all are optional here so that a sloppy server does not hide the accounts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Organization {
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(rename = "sfin-url", default)]
    pub sfin_url: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub id: Option<String>,
}

/// Version 2's login at an institution. Two logins at one bank are two connections. The
/// specification requires all but `org_url`; only the id is required here, so that a field a
/// server leaves out does not hide the accounts.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Connection {
    pub conn_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub org_id: String,
    #[serde(default)]
    pub org_url: Option<String>,
    #[serde(default)]
    pub sfin_url: String,
}
