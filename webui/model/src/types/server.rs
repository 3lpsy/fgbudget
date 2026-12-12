use fgbudget_webui_money::Style;
use serde::{Deserialize, Serialize};

use super::Id;
use crate::set_date_format;

/// How money and dates read: on this server (`About.locale`) or in the open budget, its own
/// preferences over those (`SettingsApi::locale`). A missing field reads as the default, an
/// Actual client's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Locale {
    /// The ISO 4217 code, such as `USD`.
    pub currency: String,
    /// The mark written before an amount, such as `$`.
    pub currency_symbol: String,
    /// Digits of an amount that are its fraction: minor units are 10 to this power.
    pub decimal_places: u8,
    /// `comma-dot`, `dot-comma`, `space-comma`, `apostrophe-dot` or `comma-dot-in`.
    pub number_format: String,
    /// The day a week starts on: 0 is Sunday, 6 is Saturday.
    pub first_day_of_week: u8,
    /// One of an Actual client's formats, such as `MM/dd/yyyy`.
    pub date_format: String,
    /// Amounts are shown whole; a form field keeps the fraction.
    pub hide_fraction: bool,
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            currency: "USD".into(),
            currency_symbol: "$".into(),
            decimal_places: 2,
            number_format: "comma-dot".into(),
            first_day_of_week: 0,
            date_format: "MM/dd/yyyy".into(),
            hide_fraction: false,
        }
    }
}

impl Locale {
    /// Writes and reads every amount and word date from now on this way.
    pub fn make_current(&self) {
        fgbudget_webui_money::set_style(Style::new(
            &self.number_format,
            &self.currency_symbol,
            self.decimal_places,
            self.hide_fraction,
        ));
        set_date_format(&self.date_format);
    }
}

/// The bounds of the budget and report views, so a page offers only what the server takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Views {
    /// Months past today's a budget month can be asked for.
    pub months_ahead: u32,
    /// Earlier months a category's average spending is taken over.
    pub average_months: u32,
    /// The most months one spending report covers.
    pub report_max_months: u32,
}

impl Default for Views {
    fn default() -> Self {
        Self {
            months_ahead: 24,
            average_months: 6,
            report_max_months: 24,
        }
    }
}

/// One step of one budget's run: `bank-sync`, `mail`, `inbox` or `recurring`. Times are Unix
/// seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetJob {
    pub name: String,
    pub last_run_at: Option<i64>,
    pub last_ok: Option<bool>,
    /// `None` while the schedule is off: the budget then runs only when asked.
    pub next_run_at: Option<i64>,
}

/// The jobs of one budget the signed-in person may open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BudgetJobs {
    pub budget_id: Id,
    pub running: bool,
    pub jobs: Vec<BudgetJob>,
}

/// How full the in-memory log behind the Logs page is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogBufferUse {
    pub events: u64,
    pub bytes: u64,
}
