//! The server's log in a SQLite file of its own, so the Logs page reaches back past a restart.

mod error;
mod open;
mod read;
mod retain;
mod row;
mod run;
mod text;
mod write;

#[cfg(test)]
mod tests;

pub use error::StoreError;
pub use open::LogStore;
pub use retain::Retention;
pub use run::{Running, run};
