use fgbudget_orm::recurring_suggestion;
use fgbudget_recurring_detect::Series;

use crate::RecurringError;

/// A stored suggestion with the series it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub id: String,
    pub series: Series,
}

impl Suggestion {
    pub fn read(row: &recurring_suggestion::Model) -> Result<Self, RecurringError> {
        let series = serde_json::from_str(&row.payload).map_err(|_| RecurringError::Payload)?;
        Ok(Self {
            id: row.id.clone(),
            series,
        })
    }
}
