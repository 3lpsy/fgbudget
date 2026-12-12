use std::any::Any;
use std::sync::Arc;

use chrono::DateTime;
use fgbudget_actual_queries::{Date, QueryError, preferences};
use fgbudget_changes::Now;
use fgbudget_config::{LOCALE_PREFERENCES, Locale};
use fgbudget_open_budgets::{ReadLease, RegistryError};
use fgbudget_orm::file;
use fgbudget_utils::error_chain;
use fgbudget_wire_meta::ApiError;
use sea_orm::DatabaseConnection;

use super::ScopeSettings;

/// One budget, held for the rest of a request to read it, beside other readers once its copy
/// is open and current. Nothing here changes it: `OpenBudget` is the budget held to write.
pub struct ReadBudget<'a> {
    lease: ReadLease<'a>,
    file: file::Model,
    now: Now,
    settings: Arc<ScopeSettings>,
}

/// A budget that could not be used, as the request is answered.
pub(super) fn refused(error: RegistryError) -> ApiError {
    if let Some(why) = error.clock_ahead() {
        return ApiError::conflict(why);
    }
    match error {
        RegistryError::NeedsUpload => {
            ApiError::conflict("This budget was reset: upload it again from an Actual client")
        }
        RegistryError::Deleted => ApiError::not_found("Budget not found"),
        error => {
            tracing::error!(error = %error_chain(&error), "the budget could not be used");
            ApiError::panic("Internal server error")
        }
    }
}

impl<'a> ReadBudget<'a> {
    pub(super) fn new(
        lease: ReadLease<'a>,
        file: file::Model,
        now: Now,
        settings: Arc<ScopeSettings>,
    ) -> Self {
        Self {
            lease,
            file,
            now,
            settings,
        }
    }

    pub fn file(&self) -> &file::Model {
        &self.file
    }

    /// The moment of this request, the same for every change it builds.
    pub fn now(&self) -> Now {
        self.now
    }

    /// The server's settings a handler words and bounds its answers with.
    pub fn settings(&self) -> &ScopeSettings {
        &self.settings
    }

    /// How money and dates read in this budget: its own preferences over the server's
    /// `[locale]`. Remembered until the budget changes, as a client's sync may change them.
    pub async fn locale(&mut self) -> Result<Arc<Locale>, ApiError> {
        let server = self.settings.locale.clone();
        let read = async move |live: &DatabaseConnection| {
            let rows = preferences(live, &LOCALE_PREFERENCES).await;
            let rows = rows.map_err(|error| match error {
                QueryError::Db(error) => ApiError::from(error),
                _ => ApiError::panic("Internal server error"),
            })?;
            let rows = rows.iter().map(|(id, value)| (id.as_str(), value.as_str()));
            Ok(server.with_preferences(rows))
        };
        self.remembered("locale".to_owned(), read).await
    }

    /// The day a stored wall time in milliseconds falls on in the server's zone.
    pub fn date_of_millis(&self, millis: i64) -> Option<Date> {
        self.settings
            .date_of(DateTime::from_timestamp_millis(millis)?)
    }

    /// The live copy, for reading. Opened on first use and brought up to its log.
    pub async fn db(&mut self) -> Result<&DatabaseConnection, ApiError> {
        let budget = self.lease.budget(&self.file, self.now.millis).await;
        Ok(budget.map_err(refused)?.db())
    }

    /// Runs `work` unless its answer is remembered from an earlier request, and remembers
    /// it until the budget next changes. `key` names the question and everything it depends
    /// on beside the budget, the day included when the answer moves with it.
    pub async fn remembered<T, F>(&mut self, key: String, work: F) -> Result<Arc<T>, ApiError>
    where
        T: Any + Send + Sync,
        F: AsyncFnOnce(&DatabaseConnection) -> Result<T, ApiError>,
    {
        let memo = self.lease.memo(&self.file, self.now.millis).await;
        let memo = memo.map_err(refused)?;
        if let Some(found) = memo.get::<T>(&key) {
            return Ok(found);
        }
        let answer = work(self.db().await?).await?;
        Ok(memo.put(key, answer))
    }

    /// Whether other readers may hold the budget beside this request now.
    pub fn is_shared(&self) -> bool {
        self.lease.is_shared()
    }

    /// The lease and the row it was taken for, for `OpenBudget` to write through.
    pub(super) fn parts(&mut self) -> (&mut ReadLease<'a>, &file::Model) {
        (&mut self.lease, &self.file)
    }
}
