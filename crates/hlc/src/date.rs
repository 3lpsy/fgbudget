pub(crate) const DAY_MS: u64 = 86_400_000;

// Days from 0000-03-01 to 1970-01-01, and the days in a 400-year Gregorian cycle.
const EPOCH_SHIFT: u64 = 719_468;
const ERA_DAYS: u64 = 146_097;

/// Year, month and day of a day count since 1970-01-01, in the proleptic Gregorian calendar.
/// Years start in March here, so the leap day falls at the end of one.
pub(crate) fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + EPOCH_SHIFT;
    let era = shifted / ERA_DAYS;
    let day_of_era = shifted % ERA_DAYS;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// The inverse, or `None` before 1970. A day past the month's end lands in the next month; the
/// parser catches that by printing the result back.
pub(crate) fn days_from_civil(year: u64, month: u64, day: u64) -> Option<u64> {
    let year = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let era = year / 400;
    let year_of_era = year % 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day.checked_sub(1)?;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    (era * ERA_DAYS + day_of_era).checked_sub(EPOCH_SHIFT)
}
