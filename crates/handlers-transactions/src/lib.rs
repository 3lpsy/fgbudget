//! Transactions, the inbox and merges: what `/transactions`, `/inbox` and `/merges` answer.
//! Each of the three calls the others, so they share a crate.

pub mod inbox;
pub mod merges;
pub mod transactions;
