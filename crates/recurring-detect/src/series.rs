use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::cadence::Cadence;
use crate::usual::Usual;

/// One suggested subscription or bill. Amounts are signed like the charges they come from.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Series {
    pub payee: String,
    pub account: String,
    pub cadence: Cadence,
    /// The amount to expect: the latest price level, or the median of a variable bill.
    pub typical: i64,
    /// The charge of the smallest magnitude.
    pub lowest: i64,
    /// The charge of the largest magnitude.
    pub highest: i64,
    pub first: NaiveDate,
    pub last: NaiveDate,
    pub next_due: NaiveDate,
    /// The day of the month most charges fall on, 31 for the month's last day; none for a week
    /// cadence.
    #[serde(default)]
    pub day_of_month: Option<u32>,
    /// 0 to 100, from how many charges there are and how well their dates fit.
    pub confidence: u8,
    /// Cycles inside the series with no charge.
    pub missed_cycles: u32,
    /// Times the amount moved to a new level and stayed.
    pub price_steps: u32,
    /// The amounts share no tight band (a utility bill): expect a range, not `typical`.
    pub variable: bool,
    /// Charge ids, oldest first.
    pub charges: Vec<String>,
}

impl Series {
    /// The day a schedule of this series starts on: its next due date, or the occurrence a step
    /// before when a short month cut the next date below the series' day, so a month-end
    /// series keeps month ends.
    pub fn recurrence_start(&self) -> NaiveDate {
        // A yearly step cut from February 29 stays on the 28th: years have no month-end pattern.
        let is_month_step = matches!(
            self.cadence,
            Cadence::Monthly | Cadence::Quarterly | Cadence::TwiceAYear
        );
        // A payload without the day stands on its last charge's.
        let day = self.day_of_month.unwrap_or_else(|| self.last.day());
        if !is_month_step || day <= self.next_due.day() {
            return self.next_due;
        }
        let before = Usual::DayOfMonth(day).step_back(self.cadence, self.next_due);
        before.unwrap_or(self.next_due)
    }

    /// Stable text for one subscription: the same one found again next week gives the same
    /// text, a second one at the payee with a clearly different amount does not.
    pub fn fingerprint(&self) -> String {
        let band = if self.variable {
            "variable".to_owned()
        } else {
            bucket(self.typical.saturating_abs()).to_string()
        };
        format!(
            "{}|{}|{}|{}",
            self.payee,
            self.account,
            self.cadence.as_str(),
            band
        )
    }
}

/// The floor of the amount's bucket. Each bucket is at most a tenth wide, so amounts more
/// than a tenth apart never share one.
fn bucket(magnitude: i64) -> i64 {
    let mut floor = 1_i64;
    loop {
        let next = floor.saturating_add((floor / 10).max(1));
        if next > magnitude || next == floor {
            return floor;
        }
        floor = next;
    }
}
