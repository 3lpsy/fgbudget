use std::fmt;

use serde::{Deserialize, Serialize};

use super::month::{InvalidDate, Month};
use super::order::is_day_first;

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// A calendar day. Travels as `YYYY-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date {
    month: Month,
    day: u8,
}

fn days_in(month: Month) -> u8 {
    let year = month.year();
    let is_leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    match month.month() {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

impl Date {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, InvalidDate> {
        let month = Month::new(year, month)?;
        if day >= 1 && day <= days_in(month) {
            Ok(Self { month, day })
        } else {
            Err(InvalidDate)
        }
    }

    /// The nearest real day, for dates built from literals.
    pub fn clamped(year: u16, month: u8, day: u8) -> Self {
        let month = Month::clamped(year, month);
        Self {
            month,
            day: day.clamp(1, days_in(month)),
        }
    }

    /// The first day of a month.
    pub fn first_of(month: Month) -> Self {
        Self { month, day: 1 }
    }

    /// The last day of a month.
    pub fn last_of(month: Month) -> Self {
        let day = days_in(month);
        Self { month, day }
    }

    /// Midnight UTC as Unix seconds.
    pub fn unix(self) -> i64 {
        self.days() * 86_400
    }

    pub fn month(self) -> Month {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// Days since 1970-01-01, by the civil-calendar count.
    pub fn days(self) -> i64 {
        let (year, month) = (i64::from(self.month.year()), i64::from(self.month.month()));
        let year = if month <= 2 { year - 1 } else { year };
        let era = year.div_euclid(400);
        let year_of_era = year.rem_euclid(400);
        let shifted = (month + 9) % 12;
        let day_of_year = (153 * shifted + 2) / 5 + i64::from(self.day) - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        era * 146_097 + day_of_era - 719_468
    }

    /// The day that many days after 1970-01-01: the inverse of `days`.
    pub fn from_days(days: i64) -> Self {
        let shifted = days + 719_468;
        let era = shifted.div_euclid(146_097);
        let day_of_era = shifted.rem_euclid(146_097);
        let year_of_era =
            (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
        let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
        let shifted_month = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
        let month = if shifted_month < 10 {
            shifted_month + 3
        } else {
            shifted_month - 9
        };
        let year = year_of_era + era * 400 + i64::from(month <= 2);
        Self::clamped(
            u16::try_from(year).unwrap_or(1970),
            u8::try_from(month).unwrap_or(1),
            u8::try_from(day).unwrap_or(1),
        )
    }

    /// `Mon`.
    pub fn weekday(self) -> &'static str {
        // 1970-01-01 was a Thursday.
        WEEKDAYS[usize::try_from((self.days() + 3).rem_euclid(7)).unwrap_or(0)]
    }

    /// `Mon Nov 16`, or `Today, Mon Nov 16` on `today`. Day first, `Mon 16 Nov`, where the
    /// budget's date format puts it first.
    pub fn label(self, today: Date) -> String {
        let plain = format!("{} {}", self.weekday(), self.short());
        if self == today {
            format!("Today, {plain}")
        } else {
            plain
        }
    }

    /// `Nov 1`, or `1 Nov` where the budget's date format puts the day first.
    pub fn short(self) -> String {
        if is_day_first() {
            format!("{} {}", self.day, self.month.short())
        } else {
            format!("{} {}", self.month.short(), self.day)
        }
    }

    /// `Mar 1, 2027`, or `1 Mar 2027` where the budget's date format puts the day first.
    pub fn with_year(self) -> String {
        let year = self.month.year();
        if is_day_first() {
            format!("{} {year}", self.short())
        } else {
            format!("{}, {year}", self.short())
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{:02}", self.month, self.day)
    }
}

impl std::str::FromStr for Date {
    type Err = InvalidDate;

    fn from_str(text: &str) -> Result<Self, InvalidDate> {
        let (month, day) = text.rsplit_once('-').ok_or(InvalidDate)?;
        let month: Month = month.parse()?;
        if day.len() != 2 {
            return Err(InvalidDate);
        }
        Self::new(
            month.year(),
            month.month(),
            day.parse().map_err(|_| InvalidDate)?,
        )
    }
}

impl TryFrom<String> for Date {
    type Error = InvalidDate;

    fn try_from(text: String) -> Result<Self, InvalidDate> {
        text.parse()
    }
}

impl From<Date> for String {
    fn from(date: Date) -> Self {
        date.to_string()
    }
}

/// What time it is for the person looking: the backend says, so a fixture can hold it still.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clock {
    pub today: Date,
    /// Unix seconds.
    pub now: i64,
}

impl Clock {
    /// The clock of someone whose wall time is `utc_offset_seconds` ahead of UTC.
    pub fn at(now: i64, utc_offset_seconds: i64) -> Self {
        Self {
            today: Date::from_days((now + utc_offset_seconds).div_euclid(86_400)),
            now,
        }
    }
}

/// How long ago a Unix time was, in the largest unit that fits: `8 min ago`, `3 days ago`.
pub fn ago(now: i64, then: i64) -> String {
    let seconds = (now - then).max(0);
    match seconds {
        0..60 => "just now".to_owned(),
        60..3_600 => format!("{} min ago", seconds / 60),
        3_600..7_200 => "1 hour ago".to_owned(),
        7_200..86_400 => format!("{} hours ago", seconds / 3_600),
        86_400..172_800 => "1 day ago".to_owned(),
        _ => format!("{} days ago", seconds / 86_400),
    }
}
