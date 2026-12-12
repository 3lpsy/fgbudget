//! Text folded for search as an Actual client folds it: case and accents ignored, so "ecole"
//! finds "École". The same fold runs in Rust and, registered on a connection, in SQL.

mod fold;
mod sql;

#[cfg(test)]
mod tests;

pub use fold::fold;
pub use sql::{FOLD_FUNCTION, register};
