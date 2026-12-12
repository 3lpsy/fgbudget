use chrono::NaiveDate;
use fgbudget_actual_schedules::{Frequency, Recurs};
use fgbudget_recurring_detect::Cadence;

/// The cadence a plain recurrence is, when it is one of the seven fgbudget names.
pub fn cadence_of(recurs: &Recurs) -> Option<Cadence> {
    Some(match (recurs.frequency, recurs.interval) {
        (Frequency::Weekly, 1) => Cadence::Weekly,
        (Frequency::Weekly, 2) => Cadence::EveryTwoWeeks,
        (Frequency::Weekly, 4) => Cadence::EveryFourWeeks,
        (Frequency::Monthly, 1) => Cadence::Monthly,
        (Frequency::Monthly, 3) => Cadence::Quarterly,
        (Frequency::Monthly, 6) => Cadence::TwiceAYear,
        (Frequency::Yearly, 1) | (Frequency::Monthly, 12) => Cadence::Yearly,
        _ => return None,
    })
}

/// The recurrence written for a cadence that starts on a day.
pub fn recurs_for(cadence: Cadence, start: NaiveDate) -> Recurs {
    let (frequency, interval) = match cadence {
        Cadence::Weekly => (Frequency::Weekly, 1),
        Cadence::EveryTwoWeeks => (Frequency::Weekly, 2),
        Cadence::EveryFourWeeks => (Frequency::Weekly, 4),
        Cadence::Monthly => (Frequency::Monthly, 1),
        Cadence::Quarterly => (Frequency::Monthly, 3),
        Cadence::TwiceAYear => (Frequency::Monthly, 6),
        Cadence::Yearly => (Frequency::Yearly, 1),
    };
    Recurs {
        start,
        frequency,
        interval,
    }
}
