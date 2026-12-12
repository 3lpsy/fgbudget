//! The notices feed: what went wrong in the background, stored for people to read.

pub mod codes;
pub mod messages;
mod notice;
mod report;
mod retention;

#[cfg(test)]
mod tests;

pub use notice::{Notice, Severity, Source};
pub use report::{is_filed, is_standing, report, resolve, try_report};
pub use retention::{Retention, prune};
