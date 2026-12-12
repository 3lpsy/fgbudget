use std::str::FromStr;

use serde::Deserialize;

use crate::ConfigError;
use crate::env::Env;
use crate::report::Shown;

/// How a number is grouped and where its decimal mark is, by Actual's names for the same
/// choice (`numberFormat`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NumberFormat {
    /// `1,000.33`
    #[default]
    CommaDot,
    /// `1.000,33`
    DotComma,
    /// `1 000,33`
    SpaceComma,
    /// `1'000.33`
    ApostropheDot,
    /// `1,00,000.33`
    CommaDotIn,
}

impl NumberFormat {
    const ALL: [Self; 5] = [
        Self::CommaDot,
        Self::DotComma,
        Self::SpaceComma,
        Self::ApostropheDot,
        Self::CommaDotIn,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::CommaDot => "comma-dot",
            Self::DotComma => "dot-comma",
            Self::SpaceComma => "space-comma",
            Self::ApostropheDot => "apostrophe-dot",
            Self::CommaDotIn => "comma-dot-in",
        }
    }

    /// The mark between the whole and the fraction.
    pub fn decimal_mark(self) -> char {
        match self {
            Self::DotComma | Self::SpaceComma => ',',
            Self::CommaDot | Self::ApostropheDot | Self::CommaDotIn => '.',
        }
    }

    /// The mark between groups of digits.
    pub fn group_mark(self) -> char {
        match self {
            Self::CommaDot | Self::CommaDotIn => ',',
            Self::DotComma => '.',
            Self::SpaceComma => '\u{a0}',
            Self::ApostropheDot => '\u{2019}',
        }
    }
}

impl FromStr for NumberFormat {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let found = Self::ALL
            .into_iter()
            .find(|format| format.as_str() == value);
        found.ok_or(())
    }
}

impl Shown for NumberFormat {
    fn shown(&self) -> String {
        self.as_str().to_owned()
    }
}

/// The date formats an Actual client offers (`dateFormat`), in its spelling.
pub(crate) const DATE_FORMATS: [&str; 6] = [
    "MM/dd/yyyy",
    "dd/MM/yyyy",
    "yyyy-MM-dd",
    "MM.dd.yyyy",
    "dd.MM.yyyy",
    "dd-MM-yyyy",
];
const MAX_SYMBOL_CHARS: usize = 8;

/// The `[locale]` settings: how money and dates read when the budget itself does not say.
/// The defaults are an Actual client's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locale {
    /// The ISO 4217 code of the household's currency, such as `USD`.
    pub currency: String,
    /// The mark written before an amount, such as `$`.
    pub currency_symbol: String,
    /// How many digits of an amount are its fraction: minor units are 10 to this power.
    pub decimal_places: u8,
    pub number_format: NumberFormat,
    /// The day a week starts on: 0 is Sunday, 6 is Saturday (Actual's `firstDayOfWeekIdx`).
    pub first_day_of_week: u8,
    /// One of the formats an Actual client offers, such as `MM/dd/yyyy`.
    pub date_format: String,
    /// Amounts are shown whole (Actual's `hideFraction`). Only a budget turns it on; text a
    /// person edits and the server's own sentences keep the fraction.
    pub hide_fraction: bool,
}

impl Default for Locale {
    fn default() -> Self {
        Self {
            currency: "USD".to_owned(),
            currency_symbol: "$".to_owned(),
            decimal_places: 2,
            number_format: NumberFormat::CommaDot,
            first_day_of_week: 0,
            date_format: DATE_FORMATS[0].to_owned(),
            hide_fraction: false,
        }
    }
}

/// The `[locale]` table.
#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct LocaleFile {
    pub currency: Option<String>,
    pub currency_symbol: Option<String>,
    pub decimal_places: Option<u8>,
    pub number_format: Option<NumberFormat>,
    pub first_day_of_week: Option<u8>,
    pub date_format: Option<String>,
}

pub(crate) fn resolve(file: LocaleFile, env: &Env) -> Result<Locale, ConfigError> {
    let defaults = Locale::default();
    let currency = env.setting("FGBUDGET_LOCALE_CURRENCY", file.currency, defaults.currency)?;
    if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ConfigError::new(
            "FGBUDGET_LOCALE_CURRENCY must be three capital letters, such as USD",
        ));
    }
    let currency_symbol = env.setting(
        "FGBUDGET_LOCALE_CURRENCY_SYMBOL",
        file.currency_symbol,
        defaults.currency_symbol,
    )?;
    let is_symbol = (1..=MAX_SYMBOL_CHARS).contains(&currency_symbol.chars().count())
        && !currency_symbol
            .chars()
            .any(|c| c.is_control() || c.is_ascii_digit());
    if !is_symbol {
        return Err(ConfigError::new(
            "FGBUDGET_LOCALE_CURRENCY_SYMBOL must be 1 to 8 characters and no digit",
        ));
    }
    let number_format = env
        .setting(
            "FGBUDGET_LOCALE_NUMBER_FORMAT",
            file.number_format,
            defaults.number_format,
        )
        .map_err(|_| {
            ConfigError::new(
                "FGBUDGET_LOCALE_NUMBER_FORMAT must be comma-dot, dot-comma, space-comma, \
                 apostrophe-dot or comma-dot-in",
            )
        })?;
    let date_format = env.setting(
        "FGBUDGET_LOCALE_DATE_FORMAT",
        file.date_format,
        defaults.date_format,
    )?;
    if !DATE_FORMATS.contains(&date_format.as_str()) {
        return Err(ConfigError::new(
            "FGBUDGET_LOCALE_DATE_FORMAT must be MM/dd/yyyy, dd/MM/yyyy, yyyy-MM-dd, MM.dd.yyyy, \
             dd.MM.yyyy or dd-MM-yyyy",
        ));
    }
    Ok(Locale {
        currency,
        currency_symbol,
        decimal_places: env.number(
            "FGBUDGET_LOCALE_DECIMAL_PLACES",
            file.decimal_places,
            defaults.decimal_places,
            0..=4,
        )?,
        number_format,
        first_day_of_week: env.number(
            "FGBUDGET_LOCALE_FIRST_DAY_OF_WEEK",
            file.first_day_of_week,
            defaults.first_day_of_week,
            0..=6,
        )?,
        date_format,
        hide_fraction: false,
    })
}
