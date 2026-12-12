use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use fgbudget_actual_queries::Date;
use fgbudget_changes::Now;
use fgbudget_config::{Locale, Views};
use fgbudget_writes::{day_of, local_day, now_of};

/// What choosing and dating a budget needs from the configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeSettings {
    /// The file a request without `budget=` addresses, when its actor may open it.
    pub default_budget: Option<String>,
    /// The zone the server's "today" is taken in.
    pub timezone: Tz,
    /// How money and dates read when the budget does not say (`[locale]`).
    pub locale: Locale,
    /// How far the budget months and the reports reach (`[views]`).
    pub views: Views,
}

impl Default for ScopeSettings {
    fn default() -> Self {
        Self {
            default_budget: None,
            timezone: chrono_tz::UTC,
            locale: Locale::default(),
            views: Views::default(),
        }
    }
}

impl ScopeSettings {
    /// The calendar day an instant falls on in the configured zone.
    pub fn date_of(&self, at: DateTime<Utc>) -> Option<Date> {
        day_of(local_day(self.timezone, at)).ok()
    }

    /// The moment a change is built at: wall time and the day it is in the configured zone.
    pub fn now_at(&self, at: DateTime<Utc>) -> Option<Now> {
        now_of(self.timezone, at).ok()
    }
}
