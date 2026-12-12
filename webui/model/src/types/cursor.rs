use serde::{Deserialize, Serialize};

use super::ProviderAccount;

/// One page of a list read by cursor. `next` goes back as `PageRequest::after` to read the
/// page that follows, and is `None` on the last one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
}

/// Which page to read. Without `size` the server uses its default; without `after` the list
/// starts at its top. A size the server does not allow is refused, not shortened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

impl PageRequest {
    /// The first page, `size` items long.
    pub fn first(size: u32) -> Self {
        Self {
            size: Some(size),
            after: None,
        }
    }

    /// The page behind `page`, the same length, or none when `page` was the last.
    pub fn following<T>(&self, page: &Page<T>) -> Option<Self> {
        let after = page.next.clone()?;
        Some(Self {
            size: self.size,
            after: Some(after),
        })
    }
}

/// What an inbox item asks, as the paged inbox's `kind` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InboxKindName {
    Categorize,
    Receipt,
    Duplicate,
}

impl InboxKindName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Categorize => "categorize",
            Self::Receipt => "receipt",
            Self::Duplicate => "duplicate",
        }
    }
}

/// One page of the accounts a bank offers, by name. An empty page with `enabled` false is a
/// server without bank sync; with `waiting`, the connection used its day of requests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderAccountPage {
    pub enabled: bool,
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub retry_after_secs: Option<u32>,
    pub items: Vec<ProviderAccount>,
    pub next: Option<String>,
}
