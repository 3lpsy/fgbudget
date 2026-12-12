mod best;
mod candidate;
mod rank;
mod similarity;

pub use best::clearly_best;
pub use candidate::{AmountMatch, Candidate, MatchSettings, MatchSettingsError, Ranked};
pub use rank::rank;
pub use similarity::similarity;

#[cfg(test)]
mod tests;
