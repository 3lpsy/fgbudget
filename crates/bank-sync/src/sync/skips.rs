use std::collections::BTreeMap;

/// Why an import left a bank row out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkipReason {
    /// Not posted yet, on a server that imports posted rows only.
    Pending,
    /// Dated before the link's first day.
    BeforeStart,
    /// It matched a transaction a person deleted, which stays deleted.
    Deleted,
    /// It matched a reconciled transaction.
    Locked,
    /// A rule dropped it.
    Dropped,
    /// It could not be made a transaction, or the one it matched is gone.
    Unusable,
    /// The budget refused the row.
    Refused,
    /// The merge with a hand-entered transaction was refused.
    MergeRefused,
}

impl SkipReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::BeforeStart => "before_start",
            Self::Deleted => "deleted",
            Self::Locked => "locked",
            Self::Dropped => "dropped",
            Self::Unusable => "unusable",
            Self::Refused => "refused",
            Self::MergeRefused => "merge_refused",
        }
    }
}

/// Rows left out of an import, counted by reason.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Skips(BTreeMap<SkipReason, u32>);

impl Skips {
    pub(crate) fn add(&mut self, reason: SkipReason, count: u32) {
        if count > 0 {
            *self.0.entry(reason).or_default() += count;
        }
    }

    pub(crate) fn absorb(&mut self, other: Self) {
        for (reason, count) in other.0 {
            self.add(reason, count);
        }
    }

    pub fn total(&self) -> u32 {
        self.0.values().sum()
    }

    /// Each reason with its count, in the reasons' order.
    pub fn iter(&self) -> impl Iterator<Item = (SkipReason, u32)> + '_ {
        self.0.iter().map(|(reason, count)| (*reason, *count))
    }

    /// `reason=count` joined by commas, for a log line; empty when nothing was left out.
    pub(crate) fn words(&self) -> String {
        let said = self
            .iter()
            .map(|(reason, count)| format!("{}={count}", reason.as_str()));
        said.collect::<Vec<_>>().join(",")
    }
}
