mod candidates;
mod held;
mod manual;
mod order;
mod passes;
mod transfers;

pub use passes::MatchKind;

pub(crate) use candidates::truthy;
pub(crate) use passes::match_rows;

#[cfg(test)]
mod tests;
