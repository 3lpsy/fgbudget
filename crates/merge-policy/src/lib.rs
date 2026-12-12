//! How two transactions that are one purchase become one row, and how that is taken back:
//! the field policy, the three-way split-apart, the ranking of candidates, and how two rows of
//! two accounts become one transfer. Pure: rows in, rows out; nothing is read or written here.

mod candidates;
mod combine;
mod leg;
mod link;
mod pairing;
mod refusal;
mod snapshot;
#[cfg(test)]
mod support;
mod undo;

pub use candidates::{
    Candidate, Limits, PAYMENT_WORDS, TRANSFER_WORDS, is_plain, is_transfer_payee,
    is_transfer_text, outside_payee, rank, twins, window,
};
pub use combine::combine;
pub use leg::{Leg, Side, bank_side};
pub use link::{link, unlink};
pub use pairing::{Pairing, pairing};
pub use refusal::Refusal;
pub use snapshot::{SNAPSHOT_VERSION, Snapshot};
pub use undo::undo;
