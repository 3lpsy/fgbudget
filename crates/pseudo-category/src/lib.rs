//! Categories fgbudget shows and sums but no budget file stores. No dependencies, so it
//! compiles for wasm.

mod pseudo;
#[cfg(test)]
mod tests;

pub use pseudo::{PseudoCategory, is_free_name, is_reserved_name};
