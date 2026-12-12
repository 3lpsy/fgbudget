use chrono::{Days, Months, NaiveDate};

use crate::cadence::Cadence;

/// The most steps one gap may span: the next charge, or one or two missed cycles before it.
const MAX_STEPS: u32 = 3;

impl Cadence {
    /// Calendar months per step, for the cadences that keep a day of the month.
    pub(crate) fn months(self) -> Option<u32> {
        match self {
            Self::Monthly => Some(1),
            Self::Quarterly => Some(3),
            Self::TwiceAYear => Some(6),
            Self::Yearly => Some(12),
            Self::Weekly | Self::EveryTwoWeeks | Self::EveryFourWeeks => None,
        }
    }

    /// Days a charge may sit off its step. Week cadences stay tight so they cannot pass for
    /// one another.
    pub(crate) fn tolerance(self, drift: u32) -> i64 {
        let cap = match self {
            Self::Weekly => 2,
            Self::EveryTwoWeeks | Self::EveryFourWeeks => 3,
            _ => u32::MAX,
        };
        i64::from(drift.min(cap))
    }

    /// `from` moved on by whole steps; a calendar step clamps to the month's last day.
    pub(crate) fn advance(self, from: NaiveDate, steps: u32) -> Option<NaiveDate> {
        match self.months() {
            Some(months) => from.checked_add_months(Months::new(months.checked_mul(steps)?)),
            None => {
                let days = u64::from(self.typical_days()) * u64::from(steps);
                from.checked_add_days(Days::new(days))
            }
        }
    }

    /// Days by which `to` misses `steps` steps after `from`. Calendar steps are measured from
    /// both ends, so the 31st, the 30th and the end of February count as one day of the month.
    pub(crate) fn offset(self, from: NaiveDate, to: NaiveDate, steps: u32) -> Option<i64> {
        let Some(months) = self.months() else {
            let days = i64::from(self.typical_days()) * i64::from(steps);
            return Some((to.signed_duration_since(from).num_days() - days).abs());
        };
        let span = Months::new(months.checked_mul(steps)?);
        let forward = from
            .checked_add_months(span)
            .map(|date| to.signed_duration_since(date).num_days().abs());
        let backward = to
            .checked_sub_months(span)
            .map(|date| from.signed_duration_since(date).num_days().abs());
        match (forward, backward) {
            (Some(ahead), Some(behind)) => Some(ahead.min(behind)),
            (ahead, behind) => ahead.or(behind),
        }
    }

    /// The steps from `from` to `to` and the days off, when the gap fits this cadence.
    pub(crate) fn steps_between(
        self,
        from: NaiveDate,
        to: NaiveDate,
        drift: u32,
    ) -> Option<(u32, i64)> {
        let tolerance = self.tolerance(drift);
        (1..=MAX_STEPS).find_map(|steps| {
            let off = self.offset(from, to, steps)?;
            (off <= tolerance).then_some((steps, off))
        })
    }
}
