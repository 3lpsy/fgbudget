use crate::Locale;
use crate::locale::DATE_FORMATS;

/// The ids of the budget file's `preferences` rows that say how its money and dates read.
/// Actual's `defaultCurrencyCode` is not among them: another currency's decimal places would
/// change what a stored amount means, so the currency stays the server's.
pub const LOCALE_PREFERENCES: [&str; 4] = [
    "numberFormat",
    "dateFormat",
    "firstDayOfWeekIdx",
    "hideFraction",
];

impl Locale {
    /// This locale with a budget's own preferences (`id`, `value`) over it. A value an
    /// Actual client would not offer leaves this one's in place.
    pub fn with_preferences<'a>(&self, rows: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut locale = self.clone();
        for (id, value) in rows {
            match id {
                "numberFormat" => {
                    if let Ok(format) = value.parse() {
                        locale.number_format = format;
                    }
                }
                "dateFormat" if DATE_FORMATS.contains(&value) => {
                    locale.date_format = value.to_owned();
                }
                "firstDayOfWeekIdx" => {
                    if let Ok(day @ 0..=6) = value.parse::<u8>() {
                        locale.first_day_of_week = day;
                    }
                }
                // As a client reads it: anything but "true" shows the fraction.
                "hideFraction" => locale.hide_fraction = value == "true",
                _ => {}
            }
        }
        locale
    }
}
