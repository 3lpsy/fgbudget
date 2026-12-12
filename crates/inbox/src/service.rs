use std::sync::Arc;

use chrono::{DateTime, Utc};
use fgbudget_actual_queries::InvalidDate;
use fgbudget_categorizer::Categorizer;
use fgbudget_changes::Now;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::DbConnection;
use fgbudget_reference::ContextSource;
use fgbudget_writes::now_of;

use crate::on_request::AskLimit;
use crate::{InboxError, InboxSettings};

/// The inbox of every budget file of one server. Authorization is the caller's: every call
/// names the file it acts on and touches nothing outside it.
pub struct Inbox {
    pub(crate) db: DbConnection,
    pub(crate) budgets: Arc<Registry>,
    /// The model that suggests categories; none leaves suggestions to the budget's history.
    pub(crate) categorizer: Option<Categorizer>,
    pub(crate) settings: InboxSettings,
    /// The bounds on the suggestions people ask for themselves.
    pub(crate) asks: AskLimit,
    /// Where a model's questions find reference passages; none while context is off.
    pub(crate) reference: Option<ContextSource>,
}

impl Inbox {
    pub fn new(
        db: DbConnection,
        budgets: Arc<Registry>,
        categorizer: Option<Categorizer>,
        settings: InboxSettings,
    ) -> Result<Self, InboxError> {
        settings.ensure_valid().map_err(InboxError::Invalid)?;
        Ok(Self {
            db,
            budgets,
            categorizer,
            asks: AskLimit::new(settings.suggest_per_minute, settings.suggest_wait),
            settings,
            reference: None,
        })
    }

    /// Lets the model's questions carry passages of the budget's reference documents.
    #[must_use]
    pub fn with_reference(mut self, source: Option<ContextSource>) -> Self {
        self.reference = source;
        self
    }

    /// Whether a model is asked when the budget's own history suggests nothing.
    pub fn is_model_backed(&self) -> bool {
        self.categorizer.is_some()
    }

    pub fn settings(&self) -> &InboxSettings {
        &self.settings
    }

    /// The moment a change of the inbox is built at: today is the configured zone's.
    pub(crate) fn now(&self, at: DateTime<Utc>) -> Result<Now, InvalidDate> {
        now_of(self.settings.timezone, at)
    }
}
