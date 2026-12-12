//! How every SQLite file the server opens is tuned: one setting for the process.

mod tuning;

#[cfg(test)]
mod tests;

pub use tuning::{Synchronous, Tuning, set_tuning, tuned, tuning};
