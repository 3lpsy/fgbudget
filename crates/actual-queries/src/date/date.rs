use std::fmt;
use std::str::FromStr;

use fgbudget_actual_math::{InvalidMonth, Month};

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("date must be a calendar day from year 1 to 9999")]
pub struct InvalidDate;

/// A calendar day. A budget file stores it as the integer `YYYYMMDD`; clients write `YYYY-MM-DD`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    // YYYYMMDD, so ordering is the integer's.
    value: u32,
}

impl Date {
    pub fn new(year: u32, month: u32, day: u32) -> Result<Self, InvalidDate> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(InvalidDate);
        }
        if day == 0 || day > days_in(year, month) {
            return Err(InvalidDate);
        }
        Ok(Self {
            value: year * 10_000 + month * 100 + day,
        })
    }

    /// Reads the stored form, `20260315`.
    pub fn from_yyyymmdd(value: i64) -> Result<Self, InvalidDate> {
        let value = u32::try_from(value).map_err(|_| InvalidDate)?;
        Self::new(value / 10_000, value / 100 % 100, value % 100)
    }

    /// Reads a stored day to show it. A client checks only the shape of a date, so a day past
    /// the end of its month can be stored: it reads as the nearest calendar day, never as an
    /// error that would fail the whole list it is in.
    pub fn from_stored(value: i64) -> Self {
        let value = u32::try_from(value.clamp(10_101, 99_991_231)).unwrap_or(10_101);
        let year = (value / 10_000).clamp(1, 9999);
        let month = (value / 100 % 100).clamp(1, 12);
        let day = (value % 100).clamp(1, days_in(year, month));
        Self {
            value: year * 10_000 + month * 100 + day,
        }
    }

    pub fn to_yyyymmdd(self) -> i64 {
        i64::from(self.value)
    }

    pub fn year(self) -> u32 {
        self.value / 10_000
    }

    pub fn month(self) -> u32 {
        self.value / 100 % 100
    }

    pub fn day(self) -> u32 {
        self.value % 100
    }

    /// The day `days` later, or earlier when negative.
    pub fn add_days(self, days: i64) -> Result<Self, InvalidDate> {
        civil(self.day_number().checked_add(days).ok_or(InvalidDate)?)
    }

    /// Days from `self` to `other`, negative when `other` is earlier.
    pub fn days_until(self, other: Date) -> i64 {
        other.day_number() - self.day_number()
    }

    // Days since 0000-03-01 in the proleptic Gregorian calendar, the usual civil-day arithmetic.
    fn day_number(self) -> i64 {
        let (year, month) = (i64::from(self.year()), i64::from(self.month()));
        let year = if month <= 2 { year - 1 } else { year };
        let shifted = (month + 9) % 12;
        year * 365 + year.div_euclid(4) - year.div_euclid(100)
            + year.div_euclid(400)
            + (153 * shifted + 2) / 5
            + i64::from(self.day())
            - 1
    }

    /// The budget month the day falls in.
    pub fn budget_month(self) -> Result<Month, InvalidMonth> {
        Month::new(self.year(), self.month())
    }
}

fn civil(number: i64) -> Result<Date, InvalidDate> {
    let era = number.div_euclid(146_097);
    let day_of_era = number.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = era * 400 + year_of_era + i64::from(month <= 2);
    let part = |value: i64| u32::try_from(value).map_err(|_| InvalidDate);
    Date::new(part(year)?, part(month)?, part(day)?)
}

fn days_in(year: u32, month: u32) -> u32 {
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}",
            self.year(),
            self.month(),
            self.day()
        )
    }
}

// A failed comparison should name the day, not its integer.
impl fmt::Debug for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Date({self})")
    }
}

impl FromStr for Date {
    type Err = InvalidDate;

    /// Reads `2026-03-15` and nothing looser.
    fn from_str(text: &str) -> Result<Self, InvalidDate> {
        let mut parts = text.split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(InvalidDate);
        };
        let number = |part: &str, len: usize| {
            if part.len() != len || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(InvalidDate);
            }
            part.parse::<u32>().map_err(|_| InvalidDate)
        };
        Self::new(number(year, 4)?, number(month, 2)?, number(day, 2)?)
    }
}
