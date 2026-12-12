use std::cmp::Reverse;

use chrono::NaiveDate;

use crate::cadence::Cadence;
use crate::fit::Chain;
use crate::group::Group;
use crate::model::Limits;

/// One series in the making: a chain, plus the price levels joined onto it.
pub(crate) struct Run {
    pub cadence: Cadence,
    pub members: Vec<usize>,
    pub missed: u32,
    pub deviation: i64,
    pub price_steps: u32,
    /// Where the latest price level starts in `members`.
    pub level_from: usize,
    pub variable: bool,
}

impl Run {
    pub(crate) fn of(chain: Chain, variable: bool) -> Self {
        Self {
            cadence: chain.cadence,
            members: chain.members,
            missed: chain.missed,
            deviation: chain.deviation,
            price_steps: 0,
            level_from: 0,
            variable,
        }
    }
}

/// Charges of another band that carry a run on from its last charge.
struct Tail {
    band: usize,
    members: Vec<usize>,
    missed: u32,
    deviation: i64,
}

/// Turns each band's chain into a run, oldest first, joining the bands that continue it. A
/// chain whose charges an earlier run took is that run's later price level, not a series.
pub(crate) fn joined(mut seeds: Vec<(usize, Chain)>, group: &Group, limits: &Limits) -> Vec<Run> {
    let start = |chain: &Chain| chain.members.first().map(|&at| group.dates[at]);
    let mut starts: Vec<Option<NaiveDate>> = vec![None; group.bands.len()];
    for (band, chain) in &seeds {
        starts[*band] = start(chain);
    }
    seeds.sort_by_key(|(band, chain)| (start(chain), *band));

    let mut used = vec![false; group.dates.len()];
    let mut runs = Vec::new();
    for (band, chain) in seeds {
        if chain.members.iter().any(|&at| used[at]) {
            continue;
        }
        let mut run = Run::of(chain, false);
        extend(&mut run, band, group, &starts, &used, limits);
        for &at in &run.members {
            used[at] = true;
        }
        runs.push(run);
    }
    runs
}

/// Appends each band that starts one step after the run ends. A band whose own series was
/// already running by then is a second subscription and is left alone.
fn extend(
    run: &mut Run,
    home: usize,
    group: &Group,
    starts: &[Option<NaiveDate>],
    used: &[bool],
    limits: &Limits,
) {
    let mut level = home;
    while let Some(&end) = run.members.last() {
        let tail = group
            .bands
            .iter()
            .enumerate()
            .filter(|&(band, _)| {
                band != level && starts[band].is_none_or(|first| first > group.dates[end])
            })
            .filter_map(|(band, pool)| walk(run.cadence, end, band, pool, group, used, limits))
            .filter(|tail| is_plausible(tail, end, run.cadence, group, limits))
            .min_by_key(|tail| (Reverse(tail.members.len()), tail.band));
        let Some(tail) = tail else {
            break;
        };
        run.level_from = run.members.len();
        run.members.extend(tail.members);
        run.missed += tail.missed;
        run.deviation += tail.deviation;
        run.price_steps += 1;
        level = tail.band;
    }
}

/// The band's unused charges that follow `end` on the cadence, the first exactly one step on.
fn walk(
    cadence: Cadence,
    end: usize,
    band: usize,
    pool: &[usize],
    group: &Group,
    used: &[bool],
    limits: &Limits,
) -> Option<Tail> {
    let mut tail = Tail {
        band,
        members: Vec::new(),
        missed: 0,
        deviation: 0,
    };
    let mut from = end;
    for &at in pool {
        if used[at] || group.dates[at] <= group.dates[from] {
            continue;
        }
        let gap = cadence.steps_between(group.dates[from], group.dates[at], limits.drift);
        let Some((steps, off)) = gap else {
            continue;
        };
        if tail.members.is_empty() && steps != 1 {
            continue;
        }
        tail.members.push(at);
        tail.missed += steps - 1;
        tail.deviation += off;
        from = at;
    }
    (!tail.members.is_empty()).then_some(tail)
}

/// A new level too short to be a series of its own joins only between half and double the
/// old amount, so a one-off purchase on the due date is not taken for a new price.
fn is_plausible(tail: &Tail, end: usize, cadence: Cadence, group: &Group, limits: &Limits) -> bool {
    if tail.members.len() >= limits.required(cadence) {
        return true;
    }
    let old = group.magnitudes[end];
    tail.members.first().is_some_and(|&at| {
        let new = group.magnitudes[at];
        new <= old.saturating_mul(2) && old <= new.saturating_mul(2)
    })
}
