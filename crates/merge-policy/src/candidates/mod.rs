mod rank;
#[cfg(test)]
mod tests;
mod twins;
mod words;

pub(crate) use rank::allowed;
pub use rank::{Candidate, Limits, rank, window};
pub(crate) use twins::closeness;
pub use twins::{is_plain, twins};
pub use words::{
    PAYMENT_WORDS, TRANSFER_WORDS, is_transfer_payee, is_transfer_text, outside_payee,
};
