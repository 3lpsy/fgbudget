use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use fgbudget_inbox::Inbox;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_reference::{ContextSettings, ContextSource};
use fgbudget_writes::local_day;

use crate::ReferenceSettings;

/// Reference data for every budget of one server: the settings documents are kept by and
/// the jobs that run them. Authorization is the caller's; every call names its budget.
pub struct ReferenceJobs {
    pub(crate) db: DbConnection,
    pub(crate) budgets: Arc<Registry>,
    /// Asks the model, with the inbox's categories, examples and checks.
    pub(crate) inbox: Arc<Inbox>,
    pub(crate) settings: ReferenceSettings,
}

impl ReferenceJobs {
    /// `budgets` and `inbox` are the server's own, so a budget has one reader and writer.
    pub fn new(
        db: DbConnection,
        budgets: Arc<Registry>,
        inbox: Arc<Inbox>,
        settings: ReferenceSettings,
    ) -> Self {
        Self {
            db,
            budgets,
            inbox,
            settings,
        }
    }

    pub fn settings(&self) -> &ReferenceSettings {
        &self.settings
    }

    /// Whether a job may ask the model: the categorizer is configured.
    pub fn is_model_on(&self) -> bool {
        self.inbox.is_model_backed()
    }

    /// Today in the configured zone: what lifespans are judged against.
    pub fn today(&self, at: DateTime<Utc>) -> NaiveDate {
        local_day(self.settings.timezone, at)
    }

    /// Where questions find passages; none while `context_chars` is 0.
    pub fn context_source(&self) -> Option<ContextSource> {
        let settings = ContextSettings {
            context_chars: self.settings.context_chars,
            expiring_days: self.settings.expiring_days,
            dates: self.settings.dates,
        };
        ContextSource::new(self.db.clone(), settings)
    }
}
