use chrono::{Datelike, Days, Months, NaiveDate};

use crate::cadence::Cadence;

/// The day a month-end series keeps: the 31st, cut to each shorter month's last day.
const MONTH_END: u32 = 31;

/// Where a series falls in its cadence, read from all its charges as a person reads them, so
/// one early or late charge does not move it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Usual {
    /// 1 to 31, each cut to a shorter month's last day; 31 is the month's last day.
    DayOfMonth(u32),
    /// A week cadence's day of its cycle: days since the common era, modulo the cycle.
    DayOfCycle(i64),
}

impl Usual {
    /// The most common place among `dates` (oldest first). A charge on a month's last day also
    /// counts for the month's end; a tie goes to the place the latest charge holds.
    pub(crate) fn of(cadence: Cadence, dates: &[NaiveDate]) -> Option<Self> {
        let mut counts: Vec<(Self, usize, usize)> = Vec::new();
        for (at, date) in dates.iter().enumerate() {
            for place in places(cadence, *date) {
                match counts.iter_mut().find(|(known, _, _)| *known == place) {
                    Some((_, count, latest)) => {
                        *count += 1;
                        *latest = at;
                    }
                    None => counts.push((place, 1, at)),
                }
            }
        }
        let best = counts
            .into_iter()
            .max_by_key(|&(_, count, latest)| (count, latest));
        best.map(|(place, _, _)| place)
    }

    pub(crate) fn day_of_month(self) -> Option<u32> {
        match self {
            Self::DayOfMonth(day) => Some(day),
            Self::DayOfCycle(_) => None,
        }
    }

    /// The occurrence a charge on `date` paid: the one nearest it, early or late.
    pub(crate) fn paid_by(self, cadence: Cadence, date: NaiveDate) -> Option<NaiveDate> {
        match self {
            Self::DayOfMonth(day) => {
                let first = date.with_day(1)?;
                let months = [
                    first.checked_sub_months(Months::new(1)),
                    Some(first),
                    first.checked_add_months(Months::new(1)),
                ];
                let near = months.into_iter().flatten();
                let near = near.filter_map(|month| on_day(month, day));
                near.min_by_key(|near| (near.signed_duration_since(date).num_days().abs(), *near))
            }
            Self::DayOfCycle(place) => {
                let cycle = i64::from(cadence.typical_days());
                let mut shift = (place - cycle_day(date, cycle)).rem_euclid(cycle);
                if shift > cycle / 2 {
                    shift -= cycle;
                }
                let days = Days::new(shift.unsigned_abs());
                if shift < 0 {
                    date.checked_sub_days(days)
                } else {
                    date.checked_add_days(days)
                }
            }
        }
    }

    /// The occurrence `steps` steps after `from`, an occurrence itself.
    pub(crate) fn step(self, cadence: Cadence, from: NaiveDate, steps: u32) -> Option<NaiveDate> {
        match (self, cadence.months()) {
            (Self::DayOfMonth(day), Some(months)) => {
                let span = Months::new(months.checked_mul(steps)?);
                on_day(from.with_day(1)?.checked_add_months(span)?, day)
            }
            _ => cadence.advance(from, steps),
        }
    }

    /// The occurrence one step before `from`, an occurrence itself.
    pub(crate) fn step_back(self, cadence: Cadence, from: NaiveDate) -> Option<NaiveDate> {
        match (self, cadence.months()) {
            (Self::DayOfMonth(day), Some(months)) => on_day(
                from.with_day(1)?.checked_sub_months(Months::new(months))?,
                day,
            ),
            _ => from.checked_sub_days(Days::new(u64::from(cadence.typical_days()))),
        }
    }
}

/// The places one charge supports: its day of the month (and the month's end on its last
/// day), or its day of the cycle.
fn places(cadence: Cadence, date: NaiveDate) -> Vec<Usual> {
    if cadence.months().is_none() {
        let cycle = i64::from(cadence.typical_days());
        return vec![Usual::DayOfCycle(cycle_day(date, cycle))];
    }
    let mut places = vec![Usual::DayOfMonth(date.day())];
    if date.day() < MONTH_END && date.succ_opt().is_none_or(|next| next.day() == 1) {
        places.push(Usual::DayOfMonth(MONTH_END));
    }
    places
}

fn cycle_day(date: NaiveDate, cycle: i64) -> i64 {
    i64::from(date.num_days_from_ce()).rem_euclid(cycle)
}

/// `day` in the month that starts on `first`, cut to the month's last day.
fn on_day(first: NaiveDate, day: u32) -> Option<NaiveDate> {
    (1..=day.max(1)).rev().find_map(|cut| first.with_day(cut))
}
