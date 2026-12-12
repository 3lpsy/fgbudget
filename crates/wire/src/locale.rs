use fgbudget_wire_meta::ResponsableData;
use serde::{Deserialize, Serialize};

/// How money and dates read: on this server for a budget that does not say (`/about`), or in
/// one budget with its own preferences over those (`/locale`). The defaults are an Actual
/// client's own, so an answer without them reads as before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocaleData {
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
    /// Amounts are shown whole. Only a budget turns it on; text a person edits keeps the
    /// fraction.
    pub hide_fraction: bool,
}

impl ResponsableData for LocaleData {}

impl Default for LocaleData {
    fn default() -> Self {
        Self {
            currency: "USD".to_owned(),
            currency_symbol: "$".to_owned(),
            decimal_places: 2,
            number_format: "comma-dot".to_owned(),
            first_day_of_week: 0,
            date_format: "MM/dd/yyyy".to_owned(),
            hide_fraction: false,
        }
    }
}

/// The bounds of the budget and report views, so a page offers only what the server takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewsData {
    /// Months past today's a budget month can be asked for.
    pub months_ahead: u32,
    /// Earlier months a category's average spending is taken over.
    pub average_months: u32,
    /// The most months one spending report covers.
    pub report_max_months: u32,
}

impl Default for ViewsData {
    fn default() -> Self {
        Self {
            months_ahead: 24,
            average_months: 6,
            report_max_months: 24,
        }
    }
}
