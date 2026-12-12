use std::collections::HashSet;

use chrono::{DateTime, Utc};
use fgbudget_orm::DbConnection;
use fgbudget_orm::distinct_transaction::REASON_NOT_DUPLICATE;
use fgbudget_queries::{list_distinct, remember_distinct};

use crate::MergeError;

/// The pairs of a file a person said are not one purchase: after a split-apart, or by
/// answering "not a duplicate". Neither an import, the inbox nor the candidates offer one.
#[derive(Debug, Clone, Default)]
pub struct DistinctPairs {
    pairs: HashSet<(String, String)>,
}

impl DistinctPairs {
    pub async fn load(db: &DbConnection, file_id: &str) -> Result<Self, MergeError> {
        let pairs = list_distinct(db, file_id).await?;
        Ok(Self {
            pairs: pairs.into_iter().collect(),
        })
    }

    pub fn is_distinct(&self, a: &str, b: &str) -> bool {
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        self.pairs.contains(&(low.to_owned(), high.to_owned()))
    }
}

/// Remembers a person's "not a duplicate" for two transactions.
pub async fn remember_not_duplicate(
    db: &DbConnection,
    file_id: &str,
    a: &str,
    b: &str,
    at: DateTime<Utc>,
) -> Result<(), MergeError> {
    Ok(remember_distinct(db, file_id, a, b, REASON_NOT_DUPLICATE, at).await?)
}
