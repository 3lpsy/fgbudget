use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, Utc};
use fgbudget_notices::{Notice, Source, codes, messages, report};
use serde_json::json;

use crate::Worker;

/// The wait last filed for each connection or seeded budget, so a limit that stands through
/// many passes is one report, not one per pass.
#[derive(Default)]
pub(crate) struct Limited(Mutex<HashMap<String, DateTime<Utc>>>);

impl Worker {
    /// A bank was not asked because its connection used its day of requests. That is a wait,
    /// not a failure: the job's status is left alone and the feed gets one standing notice
    /// per budget. `key` is the connection, or the budget for seeding.
    pub(crate) fn limit_reached(&self, file_id: &str, key: &str, retry_at: DateTime<Utc>) {
        let known = self
            .limited
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), retry_at);
        if known == Some(retry_at) {
            return;
        }
        tracing::warn!(
            budget_id = file_id,
            %retry_at,
            "bank request limit reached; not asked"
        );
        let notice = Notice::warning(
            Source::BankSync,
            codes::BANK_REQUEST_LIMIT,
            messages::BANK_REQUEST_LIMIT,
        )
        .for_budget(file_id)
        .with_detail(json!({ "retry_at": retry_at.timestamp() }));
        // Stored in the background, as every notice of the worker is.
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            let db = self.db.clone();
            runtime.spawn(async move { report(&db, notice).await });
        }
    }
}
