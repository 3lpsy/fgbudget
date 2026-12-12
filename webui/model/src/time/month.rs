use std::fmt;

use serde::{Deserialize, Serialize};

/// Text that is not a `YYYY-MM` month or a `YYYY-MM-DD` date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidDate;

impl fmt::Display for InvalidDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a calendar date")
    }
}

pub(crate) const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A calendar month. Travels as `YYYY-MM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Month {
    year: u16,
    month: u8,
}

impl Month {
    pub fn new(year: u16, month: u8) -> Result<Self, InvalidDate> {
        if (1..=12).contains(&month) && (1..=9999).contains(&year) {
            Ok(Self { year, month })
        } else {
            Err(InvalidDate)
        }
    }

    /// The nearest real month, for dates built from literals.
    pub fn clamped(year: u16, month: u8) -> Self {
        Self {
            year: year.clamp(1, 9999),
            month: month.clamp(1, 12),
        }
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    /// Months since year zero, so months add and subtract as integers.
    fn index(self) -> i32 {
        i32::from(self.year) * 12 + i32::from(self.month) - 1
    }

    /// The month `count` months later, or earlier when negative. Stops at the calendar's ends.
    pub fn plus(self, count: i32) -> Self {
        let index = (self.index() + count).clamp(12, 9999 * 12 + 11);
        Self {
            year: u16::try_from(index / 12).unwrap_or(9999),
            month: u8::try_from(index % 12 + 1).unwrap_or(1),
        }
    }

    pub fn next(self) -> Self {
        self.plus(1)
    }

    pub fn previous(self) -> Self {
        self.plus(-1)
    }

    /// How many months `self` is after `other`.
    pub fn since(self, other: Self) -> i32 {
        self.index() - other.index()
    }

    /// `202611`, the form budget arithmetic reads.
    pub fn yyyymm(self) -> i64 {
        i64::from(self.year) * 100 + i64::from(self.month)
    }

    /// `November`.
    pub fn name(self) -> &'static str {
        MONTH_NAMES[usize::from(self.month - 1)]
    }

    /// `November 2026`.
    pub fn title(self) -> String {
        format!("{} {}", self.name(), self.year)
    }

    /// `Nov`.
    pub fn short(self) -> &'static str {
        &self.name()[..3]
    }

    /// `Nov 2026`.
    pub fn short_title(self) -> String {
        format!("{} {}", self.short(), self.year)
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

impl std::str::FromStr for Month {
    type Err = InvalidDate;

    fn from_str(text: &str) -> Result<Self, InvalidDate> {
        let (year, month) = text.split_once('-').ok_or(InvalidDate)?;
        if year.len() != 4 || month.len() != 2 {
            return Err(InvalidDate);
        }
        Self::new(
            year.parse().map_err(|_| InvalidDate)?,
            month.parse().map_err(|_| InvalidDate)?,
        )
    }
}

impl TryFrom<String> for Month {
    type Error = InvalidDate;

    fn try_from(text: String) -> Result<Self, InvalidDate> {
        text.parse()
    }
}

impl From<Month> for String {
    fn from(month: Month) -> Self {
        month.to_string()
    }
}
