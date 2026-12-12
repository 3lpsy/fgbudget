use fgbudget_webui_model::Date;

use crate::words::{day_before, time_of_day};

const DAY: i64 = 86_400;

/// The ranges one press sets, each ending now and so left open at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum QuickPick {
    LastHour,
    Today,
    LastWeek,
}

impl QuickPick {
    pub(crate) const ALL: [Self; 3] = [Self::LastHour, Self::Today, Self::LastWeek];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::LastHour => "Last hour",
            Self::Today => "Today",
            Self::LastWeek => "Last 7 days",
        }
    }

    /// Where the range starts, in Unix milliseconds, at `now` (Unix seconds) for a viewer
    /// whose offset from UTC at a moment `zone` gives. Today starts at the viewer's midnight.
    pub(crate) fn since_ms(self, now: i64, zone: impl Fn(i64) -> i64) -> i64 {
        match self {
            Self::LastHour => (now - 3_600) * 1_000,
            Self::Today => {
                let today = Date::from_days((now + zone(now * 1_000)).div_euclid(DAY));
                instant(today.unix() * 1_000, zone)
            }
            Self::LastWeek => (now - 7 * DAY) * 1_000,
        }
    }
}

/// Repeated wall times choose the earlier instant; skipped times move forward by the gap.
fn instant(wall_ms: i64, zone: impl Fn(i64) -> i64) -> i64 {
    let candidates = [-DAY, 0, DAY].map(|shift| wall_ms - zone(wall_ms + shift * 1_000) * 1_000);
    candidates
        .iter()
        .copied()
        .filter(|at_ms| at_ms + zone(*at_ms) * 1_000 == wall_ms)
        .min()
        .unwrap_or_else(|| *candidates.iter().max().unwrap())
}

/// A moment as a `datetime-local` field holds it, in the viewer's time: `2026-11-16T12:34`.
pub(crate) fn to_field(at_ms: i64, zone: impl Fn(i64) -> i64) -> String {
    let local = at_ms.div_euclid(1_000) + zone(at_ms);
    let in_day = local.rem_euclid(DAY);
    let day = Date::from_days(local.div_euclid(DAY));
    format!("{day}T{:02}:{:02}", in_day / 3_600, in_day / 60 % 60)
}

/// The moment a `datetime-local` field holds, in Unix milliseconds; `None` when it is empty
/// or not a time.
pub(crate) fn from_field(typed: &str, zone: impl Fn(i64) -> i64) -> Option<i64> {
    let (day, time) = typed.trim().split_once('T')?;
    let day: Date = day.parse().ok()?;
    let mut parts = time.split(':');
    let hour: i64 = parts.next()?.parse().ok()?;
    let minute: i64 = parts.next()?.parse().ok()?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    let wall_ms = (day.unix() + hour * 3_600 + minute * 60) * 1_000;
    Some(instant(wall_ms, zone))
}

/// An unchanged field keeps its exact instant, including its occurrence in a repeated hour.
pub(crate) fn field_bound(
    typed: &str,
    original: Option<i64>,
    is_end: bool,
    zone: impl Fn(i64) -> i64,
) -> Option<i64> {
    if let Some(at_ms) = original
        && typed == to_field(at_ms, &zone)
    {
        return Some(at_ms);
    }
    from_field(typed, zone).map(|at_ms| at_ms + if is_end { 59_999 } else { 0 })
}

/// A moment to the minute, with its day when that is not today: `Nov 15 12:34`.
fn moment(at_ms: i64, offset_seconds: i64, today: Date) -> String {
    let time = time_of_day(at_ms, offset_seconds);
    let time = time.get(..5).unwrap_or(&time);
    match day_before(at_ms, offset_seconds, today) {
        Some(day) => format!("{day} {time}"),
        None => time.to_owned(),
    }
}

/// The range as its chip says it, or nothing without one.
pub(crate) fn range_words(
    since_ms: Option<i64>,
    until_ms: Option<i64>,
    zone: impl Fn(i64) -> i64,
    today: Date,
) -> String {
    let said = |at_ms: i64| moment(at_ms, zone(at_ms), today);
    match (since_ms, until_ms) {
        (None, None) => String::new(),
        (Some(since), None) => format!("Since {}", said(since)),
        (None, Some(until)) => format!("Until {}", said(until)),
        (Some(since), Some(until)) => format!("{} to {}", said(since), said(until)),
    }
}
