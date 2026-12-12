use chrono::{Datelike, NaiveDate};
use fgbudget_actual_queries::{QueryError, preferences};
use sea_orm::ConnectionTrait;

/// The budget's numeric date pattern, expressed for chrono.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NumericDates(&'static str);

impl Default for NumericDates {
    fn default() -> Self {
        Self("%m/%d/%Y")
    }
}

impl NumericDates {
    pub fn from_actual(format: &str) -> Self {
        Self::default().with_preference(format)
    }

    fn with_preference(self, format: &str) -> Self {
        Self(match format {
            "MM/dd/yyyy" => "%m/%d/%Y",
            "dd/MM/yyyy" => "%d/%m/%Y",
            "MM.dd.yyyy" => "%m.%d.%Y",
            "dd.MM.yyyy" => "%d.%m.%Y",
            "dd-MM-yyyy" => "%d-%m-%Y",
            "yyyy-MM-dd" => "%Y-%m-%d",
            _ => return self,
        })
    }

    /// A synced date format takes precedence over the installation's validated default.
    pub async fn for_live(self, live: &impl ConnectionTrait) -> Result<Self, QueryError> {
        let rows = preferences(live, &["dateFormat"]).await?;
        Ok(rows
            .first()
            .map_or(self, |(_, format)| self.with_preference(format)))
    }

    pub(crate) fn parse(self, token: &str) -> Option<NaiveDate> {
        if !token.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            return None;
        }
        let token = match token.split_once('t') {
            Some((day, hour)) if hour.len() == 2 && hour.bytes().all(|c| c.is_ascii_digit()) => day,
            _ => token,
        };
        if !(8..=10).contains(&token.len()) {
            return None;
        }
        let day = NaiveDate::parse_from_str(token, self.0)
            .or_else(|_| NaiveDate::parse_from_str(token, "%Y-%m-%d"))
            .ok()?;
        (2000..=2100).contains(&day.year()).then_some(day)
    }

    pub fn find(self, line: &str) -> Option<NaiveDate> {
        super::passages::tokens(line).find_map(|token| self.parse(&token))
    }
}
