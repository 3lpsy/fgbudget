//! Times one unit of work and counts the statements it ran, so a test can hold an endpoint
//! to a budget and print what it found.

use std::cell::Cell;
use std::future::Future;
use std::time::{Duration, Instant};

use fgbudget_trace_context::count_statements;

/// The most a measured unit may cost. Time ceilings are generous: they catch a regression of
/// an order of magnitude on a loaded CI worker, not a slow day.
#[derive(Debug, Clone, Copy)]
pub struct Limit {
    pub statements: u64,
    pub millis: u128,
}

/// A unit's name with the statements and the milliseconds it may take.
pub type Listed = (&'static str, u64, u128);

/// What a test measured, and the units that went over their limit or have none.
#[derive(Default)]
pub struct Report {
    limits: &'static [Listed],
    /// Text that differs from day to day, and what a unit's name says in its place.
    renamed: Vec<(String, &'static str)>,
    over: Vec<String>,
}

impl Report {
    /// A report that holds each unit to the limit listed under its name.
    pub fn with_limits(limits: &'static [Listed]) -> Self {
        Self {
            limits,
            renamed: Vec::new(),
            over: Vec::new(),
        }
    }

    /// Shows `text` as `shown` in every unit's name, so a name with a date in it is listed.
    pub fn rename(&mut self, text: String, shown: &'static str) {
        self.renamed.push((text, shown));
    }

    fn listed(&self, name: &str) -> Option<Limit> {
        let found = self.limits.iter().find(|(listed, _, _)| *listed == name);
        found.map(|(_, statements, millis)| Limit {
            statements: *statements,
            millis: *millis,
        })
    }

    /// Runs `work` once and prints its wall time and its statements on both databases, at
    /// once: a later panic still leaves the rows before it. `limit` stands in for the listed
    /// one; a unit with neither fails the report, so nothing is measured without a budget.
    pub async fn time<F: Future>(
        &mut self,
        name: &str,
        limit: Option<Limit>,
        work: F,
    ) -> F::Output {
        let mut name = name.to_owned();
        for (text, shown) in &self.renamed {
            name = name.replace(text.as_str(), shown);
        }
        let started = Instant::now();
        let (output, db) = count_statements(work).await;
        let millis = started.elapsed().as_millis();
        let (statements, db_millis) = (db.count, db.elapsed_ms());
        eprintln!(
            "perf | {name:<58} | {millis:>7} ms | {statements:>6} statements | {db_millis:>6} db ms"
        );
        match limit.or_else(|| self.listed(&name)) {
            Some(limit) if statements > limit.statements || millis > limit.millis => {
                self.over.push(format!(
                    "{name}: {statements} statements in {millis} ms, allowed {} in {} ms",
                    limit.statements, limit.millis
                ));
            }
            Some(_) => {}
            None => self.over.push(format!("{name}: no limit is listed")),
        }
        output
    }

    /// The units over their limit or without one.
    pub fn finish(self) -> Vec<String> {
        self.over
    }
}

/// Runs `work` beside a task that wakes every millisecond and returns the longest wait between
/// two wakes: how long `work` held the test's one thread without letting anything else run.
pub async fn longest_stall<F: Future>(work: F) -> (F::Output, Duration) {
    let longest = Cell::new(Duration::ZERO);
    let ticking = async {
        let mut last = Instant::now();
        loop {
            tokio::time::sleep(Duration::from_millis(1)).await;
            let now = Instant::now();
            longest.set(longest.get().max(now - last));
            last = now;
        }
    };
    let output = tokio::select! {
        output = work => output,
        _ = ticking => unreachable!("the ticker never stops"),
    };
    (output, longest.get())
}
