//! Convert recurring charges to comparable period averages.
mod rates;
#[cfg(test)]
mod tests;
pub use rates::{Averages, Rate, Sum};
