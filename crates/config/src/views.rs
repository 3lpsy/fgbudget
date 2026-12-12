use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;

/// The `[views]` settings: how far the budget and the reports of fgbudget's own API reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Views {
    /// How many months past today's a budget month can be asked for or changed.
    pub months_ahead: u32,
    /// How many earlier months a category's average spending is taken over.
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

/// The `[views]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct ViewsFile {
    pub months_ahead: Option<u32>,
    pub average_months: Option<u32>,
    pub report_max_months: Option<u32>,
}

pub(crate) fn resolve(file: ViewsFile, env: &Env) -> Result<Views, ConfigError> {
    let defaults = Views::default();
    Ok(Views {
        months_ahead: env.number(
            "FGBUDGET_VIEWS_MONTHS_AHEAD",
            file.months_ahead,
            defaults.months_ahead,
            1..=120,
        )?,
        average_months: env.number(
            "FGBUDGET_VIEWS_AVERAGE_MONTHS",
            file.average_months,
            defaults.average_months,
            1..=24,
        )?,
        report_max_months: env.number(
            "FGBUDGET_VIEWS_REPORT_MAX_MONTHS",
            file.report_max_months,
            defaults.report_max_months,
            1..=120,
        )?,
    })
}
