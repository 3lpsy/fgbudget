//! The recurring pass over one budget: detection, the move of paid next dates and the notices
//! that say what changed. The worker runs it after a bank sync; a person runs it on request.

mod error;
mod memory;
#[cfg(test)]
mod tests;
mod upkeep;

pub use error::UpkeepError;
pub use upkeep::{Kept, Upkeep};
