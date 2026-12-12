//! The server's feature switches and the state of its background jobs, in memory.

mod activity;
mod features;
pub mod jobs;

#[cfg(test)]
mod tests;

pub use activity::{Activity, JobSource, JobState};
pub use features::Features;
