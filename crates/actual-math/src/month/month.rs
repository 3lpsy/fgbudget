use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("month must be a year from 1 to 9999 and a month from 1 to 12")]
pub struct InvalidMonth;

/// A calendar month. Budget files write it as the integer `YYYYMM` (`zero_budgets.month`) and as
/// the string `YYYY-MM` (`zero_budget_months.id`); both forms are read here.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    // Months since year 0, so ordering and stepping are integer arithmetic.
    index: u32,
}

impl Month {
    pub fn new(year: u32, month: u32) -> Result<Self, InvalidMonth> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return Err(InvalidMonth);
        }
        Ok(Self {
            index: year * 12 + month - 1,
        })
    }

    /// Reads the integer form, `202601`.
    pub fn from_yyyymm(value: i64) -> Result<Self, InvalidMonth> {
        let value = u32::try_from(value).map_err(|_| InvalidMonth)?;
        Self::new(value / 100, value % 100)
    }

    pub fn year(self) -> u32 {
        self.index / 12
    }

    pub fn month(self) -> u32 {
        self.index % 12 + 1
    }

    pub fn to_yyyymm(self) -> u32 {
        self.year() * 100 + self.month()
    }

    /// Every month from this one through `last`, in order. Empty when `last` is earlier.
    pub fn through(self, last: Month) -> impl Iterator<Item = Month> {
        (self.index..=last.index).map(|index| Month { index })
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year(), self.month())
    }
}

// A failed comparison should name the month, not its index.
impl fmt::Debug for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Month({self})")
    }
}

impl FromStr for Month {
    type Err = InvalidMonth;

    /// Reads the string form, `2026-01`, and nothing looser.
    fn from_str(text: &str) -> Result<Self, InvalidMonth> {
        let (year, month) = text.split_once('-').ok_or(InvalidMonth)?;
        let is_digits =
            |part: &str, len| part.len() == len && part.bytes().all(|b| b.is_ascii_digit());
        if !is_digits(year, 4) || !is_digits(month, 2) {
            return Err(InvalidMonth);
        }
        let number = |part: &str| part.parse::<u32>().map_err(|_| InvalidMonth);
        Self::new(number(year)?, number(month)?)
    }
}
