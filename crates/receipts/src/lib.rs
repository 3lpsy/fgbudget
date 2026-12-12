//! Receipt mail into structured receipts: read the raw messages an inbound mail service left
//! in a bucket, parse each one as untrusted input, have a local model transcribe the receipt,
//! check its arithmetic in Rust and rank the bank transactions it could belong to.

pub mod extract;
pub mod matching;
pub mod message;
pub mod store;
mod text;
