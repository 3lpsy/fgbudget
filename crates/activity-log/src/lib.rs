//! The activity log: who did what to a budget through a feature, as ids, codes and counts.

pub mod codes;
mod entry;
mod record;

#[cfg(test)]
mod tests;

pub use entry::{Actor, Entry};
pub use record::{prune, record};
