use std::collections::HashSet;

use chrono::NaiveDate;

use crate::InputError;

pub(crate) const MAX_CATEGORIES: usize = 200;
pub(crate) const MAX_RECEIPT_LINES: usize = 40;
const MAX_ID_CHARS: usize = 64;
/// The reply's word for "no category fits"; no category id may equal it.
pub(crate) const NONE: &str = "none";

/// One budget category the model may choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: String,
    pub group: String,
    pub name: String,
}

/// The categories of one request, checked once: ids are unique and made only of characters
/// that cannot be confused with prompt text, so the reply's enum is exactly this list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySet(Vec<Category>);

impl CategorySet {
    pub fn new(categories: Vec<Category>) -> Result<Self, InputError> {
        if categories.is_empty() || categories.len() > MAX_CATEGORIES {
            return Err(InputError::CategoryCount(MAX_CATEGORIES));
        }
        let mut seen = HashSet::new();
        for category in &categories {
            if !is_category_id(&category.id) {
                return Err(InputError::CategoryId);
            }
            if !seen.insert(category.id.as_str()) {
                return Err(InputError::DuplicateCategory);
            }
        }
        Ok(Self(categories))
    }

    pub fn is_known(&self, id: &str) -> bool {
        self.0.iter().any(|category| category.id == id)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &Category> {
        self.0.iter()
    }
}

fn is_category_id(id: &str) -> bool {
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    !id.is_empty() && id.len() <= MAX_ID_CHARS && id.chars().all(is_allowed) && id != NONE
}

/// A past decision, shown to the model as a hint: this payee went to this category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    pub payee: String,
    pub category_id: String,
}

/// One line of a receipt. The amount is context for the model and is never read back from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineItem {
    pub text: String,
    pub amount_minor: i64,
}

/// The transaction to categorize. Every text field is untrusted: it comes from a bank, an
/// email or a receipt, and is cleaned and cut before the model sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub payee: String,
    /// Positive is money into the account.
    pub amount_minor: i64,
    pub date: NaiveDate,
    pub account: String,
    pub notes: Option<String>,
    /// Receipt lines when a receipt was matched; only the first 20 are shown.
    pub line_items: Vec<LineItem>,
    /// Passages of the household's reference documents that may say what this was; only
    /// the first 10 are shown, each cut to 400 characters.
    pub context: Vec<String>,
}
