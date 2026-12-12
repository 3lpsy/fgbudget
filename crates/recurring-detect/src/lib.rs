//! Subscriptions and bills found in a budget's history: charges in, suggested series out.

mod bands;
mod cadence;
mod detect;
mod due;
mod fit;
mod group;
mod join;
mod model;
mod series;
mod step;
mod usual;

#[cfg(test)]
mod tests;

pub use cadence::Cadence;
pub use detect::{detect, detect_where};
pub use model::{Charge, Settings};
pub use series::Series;
