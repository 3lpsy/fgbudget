use chrono::NaiveDate;

use crate::bands;
use crate::due;
use crate::fit::{self, Chain};
use crate::join::{self, Run};
use crate::model::{Charge, Limits};
use crate::series::Series;
use crate::usual::Usual;

/// A variable bill's highest charge is at most this many times its lowest.
const VARIABLE_SPREAD: i64 = 3;

/// The payments of one payee in one account, oldest first, as parallel columns.
pub(crate) struct Group {
    pub dates: Vec<NaiveDate>,
    /// Amounts as positive magnitudes.
    pub magnitudes: Vec<i64>,
    /// Amount bands, each a list of positions into the columns.
    pub bands: Vec<Vec<usize>>,
}

/// The series of one group. `charges` are payments (negative), sorted oldest first.
pub(crate) fn series_of(charges: &[&Charge], today: NaiveDate, limits: &Limits) -> Vec<Series> {
    let magnitudes: Vec<i64> = charges
        .iter()
        .map(|charge| charge.amount.saturating_neg())
        .collect();
    let bands = bands::split(&magnitudes, limits.tolerance_percent);
    let dates = charges.iter().map(|charge| charge.date).collect();
    let group = Group {
        dates,
        magnitudes,
        bands,
    };

    let seeds: Vec<(usize, Chain)> = group
        .bands
        .iter()
        .enumerate()
        .filter_map(|(band, pool)| Some((band, fit::pick(pool, &group.dates, limits)?)))
        .collect();
    let runs: Vec<Run> = if seeds.is_empty() {
        variable(&group, limits).into_iter().collect()
    } else {
        join::joined(seeds, &group, limits)
    };
    runs.iter()
        .filter_map(|run| build(run, charges, &group, today, limits))
        .collect()
}

/// A bill whose amount moves too much for a band (a utility): the whole group on one cadence.
fn variable(group: &Group, limits: &Limits) -> Option<Run> {
    let everything: Vec<usize> = (0..group.dates.len()).collect();
    let chain = fit::pick(&everything, &group.dates, limits)?;
    let amounts = || chain.members.iter().map(|&at| group.magnitudes[at]);
    let (lowest, highest) = (amounts().min()?, amounts().max()?);
    (highest <= lowest.saturating_mul(VARIABLE_SPREAD)).then(|| Run::of(chain, true))
}

/// The suggestion for one run, or nothing when the run is stale.
fn build(
    run: &Run,
    charges: &[&Charge],
    group: &Group,
    today: NaiveDate,
    limits: &Limits,
) -> Option<Series> {
    let (first, last) = (*run.members.first()?, *run.members.last()?);
    let last_date = group.dates[last];
    if due::is_stale(run.cadence, last_date, today, limits.drift) {
        return None;
    }
    let amounts = || run.members.iter().map(|&at| group.magnitudes[at]);
    let level = run.members.get(run.level_from..)?;
    let dates: Vec<NaiveDate> = run.members.iter().map(|&at| group.dates[at]).collect();
    let usual = Usual::of(run.cadence, &dates)?;
    Some(Series {
        payee: charges[first].payee.clone(),
        account: charges[first].account.clone(),
        cadence: run.cadence,
        typical: -median(level.iter().map(|&at| group.magnitudes[at]).collect())?,
        lowest: -amounts().min()?,
        highest: -amounts().max()?,
        first: group.dates[first],
        last: last_date,
        next_due: due::next_due(run.cadence, last_date, usual, today, limits.drift),
        day_of_month: usual.day_of_month(),
        confidence: confidence(run, run.cadence.tolerance(limits.drift)),
        missed_cycles: run.missed,
        price_steps: run.price_steps,
        variable: run.variable,
        charges: run
            .members
            .iter()
            .map(|&at| charges[at].id.clone())
            .collect(),
    })
}

/// The middle amount; of an even count, the upper of the two.
fn median(mut magnitudes: Vec<i64>) -> Option<i64> {
    magnitudes.sort_unstable();
    magnitudes.get(magnitudes.len() / 2).copied()
}

/// 50 for two charges up to 90 for six or more, up to 10 for dates that sit on their steps,
/// less 5 per missed cycle and 10 for a variable amount.
fn confidence(run: &Run, tolerance: i64) -> u8 {
    let count = i64::try_from(run.members.len()).unwrap_or(i64::MAX);
    let gaps = (count - 1).max(1);
    let fit = 10 - (10 * run.deviation / (gaps * tolerance.max(1))).clamp(0, 10);
    let missed = 5 * i64::from(run.missed.min(4));
    let unsure = if run.variable { 10 } else { 0 };
    let score = 30 + 10 * count.min(6) + fit - missed - unsure;
    u8::try_from(score.clamp(0, 100)).unwrap_or(0)
}
