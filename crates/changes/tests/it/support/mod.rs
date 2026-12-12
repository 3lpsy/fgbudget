//! Labels and table dumps for the vector tests, mirroring tests/compat/changes/generate.js.
#![allow(dead_code)]

mod dump;
mod labels;
mod steps;

pub use dump::{TABLES, dump, loose};
pub use labels::Labels;
pub use steps::run_step;
