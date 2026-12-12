use chrono::NaiveDate;

use crate::cadence::Cadence;

const MAX_DRIFT_DAYS: u32 = 10;
const MAX_TOLERANCE_PERCENT: u32 = 100;

/// One transaction of the budget's history. Amount is signed minor units (negative = payment).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charge {
    pub id: String,
    pub date: NaiveDate,
    pub amount: i64,
    /// Payee id.
    pub payee: String,
    /// Account id.
    pub account: String,
}

/// The `[recurring]` detection settings. Out-of-range values are bounded on use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Charges a series needs, 2 to 12. Yearly and twice a year always need two.
    pub min_occurrences: u32,
    pub date_drift_days: u32,
    pub amount_tolerance_percent: u32,
    pub max_suggestions: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            min_occurrences: 3,
            date_drift_days: 4,
            amount_tolerance_percent: 15,
            max_suggestions: 100,
        }
    }
}

/// Settings with every bound applied, so the rest of the crate never checks a range.
pub(crate) struct Limits {
    pub min_occurrences: usize,
    pub drift: u32,
    pub tolerance_percent: i64,
}

impl Limits {
    pub(crate) fn of(settings: &Settings) -> Self {
        Self {
            min_occurrences: usize::try_from(settings.min_occurrences.clamp(2, 12)).unwrap_or(2),
            drift: settings.date_drift_days.min(MAX_DRIFT_DAYS),
            tolerance_percent: i64::from(
                settings.amount_tolerance_percent.min(MAX_TOLERANCE_PERCENT),
            ),
        }
    }

    /// Charges a series of this cadence needs: a year of history holds few long cycles.
    pub(crate) fn required(&self, cadence: Cadence) -> usize {
        match cadence {
            Cadence::Yearly | Cadence::TwiceAYear => 2,
            _ => self.min_occurrences,
        }
    }
}
