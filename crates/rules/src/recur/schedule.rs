use chrono::{Datelike, Days, NaiveDate, Weekday};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frequency {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

/// One recurrence rule in the sense of iCalendar's RRULE, as upstream hands it to rSchedule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Recurrence {
    pub start: NaiveDate,
    pub frequency: Frequency,
    pub interval: u32,
    pub count: Option<u32>,
    pub end: Option<NaiveDate>,
    /// 1 to 31, or negative from the end of the month.
    pub days_of_month: Vec<i32>,
    /// A weekday with its ordinal in the month: `(Mon, 2)`, `(Fri, -1)`.
    pub weekdays: Vec<(Weekday, i32)>,
}

/// A recurring date: the union of its rules' occurrences, at day precision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schedule {
    pub(crate) rules: Vec<Recurrence>,
}

impl Schedule {
    pub fn is_on(&self, day: NaiveDate) -> bool {
        self.rules.iter().any(|rule| rule.is_on(day))
    }

    /// Whether any occurrence falls within `days` of `day`, either side, ends included.
    pub fn is_near(&self, day: NaiveDate, days: u64) -> bool {
        let Some(first) = day.checked_sub_days(Days::new(days)) else {
            return false;
        };
        first
            .iter_days()
            .take(2 * days as usize + 1)
            .any(|d| self.is_on(d))
    }

    /// The first occurrence on or after `day`, looking at most `horizon` days ahead.
    pub fn next_from(&self, day: NaiveDate, horizon: usize) -> Option<NaiveDate> {
        day.iter_days().take(horizon).find(|d| self.is_on(*d))
    }

    /// The last occurrence before `day`, looking at most `horizon` days back: where a
    /// recurrence that has run out of occurrences ended.
    pub fn last_before(&self, day: NaiveDate, horizon: usize) -> Option<NaiveDate> {
        let mut at = day.pred_opt()?;
        for _ in 0..horizon {
            if self.is_on(at) {
                return Some(at);
            }
            at = at.pred_opt()?;
        }
        None
    }
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next.0, next.1, 1)
        .and_then(|d| d.pred_opt())
        .map_or(28, |d| d.day())
}

fn month_index(day: NaiveDate) -> i64 {
    i64::from(day.year()) * 12 + i64::from(day.month0())
}

impl Recurrence {
    fn is_on(&self, day: NaiveDate) -> bool {
        if day < self.start || self.end.is_some_and(|end| day > end) || !self.is_on_pattern(day) {
            return false;
        }
        self.count
            .is_none_or(|count| self.ordinal(day) <= u64::from(count))
    }

    /// Whether `day` is on the rule's grid, ignoring its start, end and count.
    fn is_on_pattern(&self, day: NaiveDate) -> bool {
        let interval = i64::from(self.interval);
        match self.frequency {
            Frequency::Daily => (day - self.start).num_days() % interval == 0,
            Frequency::Weekly => (day - self.start).num_days() % (7 * interval) == 0,
            Frequency::Monthly => {
                (month_index(day) - month_index(self.start)) % interval == 0
                    && self.is_day_of_month(day)
            }
            Frequency::Yearly => {
                i64::from(day.year() - self.start.year()) % interval == 0
                    && day.month() == self.start.month()
                    && day.day() == self.start.day()
            }
        }
    }

    fn is_day_of_month(&self, day: NaiveDate) -> bool {
        let length = days_in_month(day.year(), day.month()) as i32;
        let dom = day.day() as i32;
        if !self.weekdays.is_empty() {
            let nth = (dom - 1) / 7 + 1;
            let nth_from_end = -((length - dom) / 7 + 1);
            return self.weekdays.iter().any(|(weekday, n)| {
                *weekday == day.weekday() && (*n == nth || *n == nth_from_end)
            });
        }
        if self.days_of_month.is_empty() {
            return day.day() == self.start.day();
        }
        self.days_of_month.iter().any(|n| {
            if *n > 0 {
                *n == dom
            } else {
                length + 1 + *n == dom
            }
        })
    }

    /// The 1-based position of `day` among the rule's occurrences. `day` is one of them.
    fn ordinal(&self, day: NaiveDate) -> u64 {
        let span = (day - self.start).num_days().unsigned_abs();
        match self.frequency {
            Frequency::Daily => span / u64::from(self.interval) + 1,
            Frequency::Weekly => span / (7 * u64::from(self.interval)) + 1,
            // Months and years can skip (the 31st, 29 February), so their days are counted.
            Frequency::Monthly | Frequency::Yearly => self
                .start
                .iter_days()
                .take_while(|d| *d <= day)
                .filter(|d| self.is_on_pattern(*d))
                .count() as u64,
        }
    }
}
