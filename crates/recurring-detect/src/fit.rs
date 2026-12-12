use std::cmp::Reverse;

use chrono::NaiveDate;

use crate::cadence::Cadence;
use crate::model::Limits;

/// Charges that follow one cadence, as positions in the group, oldest first.
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    pub cadence: Cadence,
    pub members: Vec<usize>,
    /// Cycles inside the chain with no charge.
    pub missed: u32,
    /// Days the gaps are off their steps, summed.
    pub deviation: i64,
}

/// The best chain ending at one charge of the pool.
#[derive(Clone, Copy)]
struct Node {
    len: u32,
    missed: u32,
    deviation: i64,
    prev: Option<usize>,
}

impl Node {
    fn is_better_than(&self, other: &Self) -> bool {
        (other.len, self.missed, self.deviation) < (self.len, other.missed, other.deviation)
    }
}

/// The cadence that explains most of the pool, when one makes a series. `pool` is positions
/// into `dates`, oldest first.
pub(crate) fn pick(pool: &[usize], dates: &[NaiveDate], limits: &Limits) -> Option<Chain> {
    Cadence::ALL
        .into_iter()
        .filter_map(|cadence| longest(pool, dates, cadence, limits.drift))
        .filter(|chain| is_series(chain, pool, dates, limits))
        .min_by_key(|chain| {
            let drift = anchored(chain, dates, limits.drift);
            (
                Reverse(chain.members.len()),
                chain.missed,
                drift,
                chain.cadence,
            )
        })
}

/// The longest run of pool charges whose gaps are each one to three steps of the cadence.
fn longest(pool: &[usize], dates: &[NaiveDate], cadence: Cadence, drift: u32) -> Option<Chain> {
    // No gap longer than this fits, so the look back stops there.
    let reach = 3 * i64::from(cadence.typical_days()) + cadence.tolerance(drift) + 8;
    let mut nodes: Vec<Node> = Vec::with_capacity(pool.len());
    for (at, &charge) in pool.iter().enumerate() {
        let mut node = Node {
            len: 1,
            missed: 0,
            deviation: 0,
            prev: None,
        };
        for before in (0..at).rev() {
            let from = dates[pool[before]];
            if dates[charge].signed_duration_since(from).num_days() > reach {
                break;
            }
            let Some((steps, off)) = cadence.steps_between(from, dates[charge], drift) else {
                continue;
            };
            let via = Node {
                len: nodes[before].len + 1,
                missed: nodes[before].missed + steps - 1,
                deviation: nodes[before].deviation + off,
                prev: Some(before),
            };
            if via.is_better_than(&node) {
                node = via;
            }
        }
        nodes.push(node);
    }

    // Among equal chains the one ending latest wins: it is the one still running.
    let mut end = 0;
    for (at, node) in nodes.iter().enumerate() {
        if !nodes.get(end)?.is_better_than(node) {
            end = at;
        }
    }
    let best = *nodes.get(end)?;
    let mut members = Vec::new();
    let mut at = Some(end);
    while let Some(position) = at {
        members.push(pool[position]);
        at = nodes[position].prev;
    }
    members.reverse();
    Some(Chain {
        cadence,
        members,
        missed: best.missed,
        deviation: best.deviation,
    })
}

/// Enough charges, fewer missed cycles than charges, and few pool charges left between them:
/// a chain picked out of frequent purchases is not a series.
fn is_series(chain: &Chain, pool: &[usize], dates: &[NaiveDate], limits: &Limits) -> bool {
    let (Some(&first), Some(&last)) = (chain.members.first(), chain.members.last()) else {
        return false;
    };
    let len = chain.members.len();
    let inside = pool
        .iter()
        .filter(|&&at| dates[at] >= dates[first] && dates[at] <= dates[last])
        .count();
    let extras = inside.saturating_sub(len);
    len >= limits.required(chain.cadence)
        && usize::try_from(chain.missed).is_ok_and(|missed| missed < len)
        && extras * 2 < len
}

/// Days the charges are off a schedule counted from the first one. Unlike gap by gap, this
/// tells a 28 day cycle from a monthly one: the wrong cadence drifts further every step.
fn anchored(chain: &Chain, dates: &[NaiveDate], drift: u32) -> i64 {
    let Some(&first) = chain.members.first() else {
        return 0;
    };
    let mut steps = 0_u32;
    let mut total = 0_i64;
    for pair in chain.members.windows(2) {
        let (from, to) = (dates[pair[0]], dates[pair[1]]);
        steps += chain
            .cadence
            .steps_between(from, to, drift)
            .map_or(1, |(count, _)| count);
        total += chain.cadence.offset(dates[first], to, steps).unwrap_or(0);
    }
    total
}
