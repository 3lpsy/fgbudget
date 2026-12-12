//! Where everything lives: the paths, and the places the navigation lists.

mod paths;
mod place;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use place::{Offered, Place};

pub mod path {
    pub use crate::paths::*;
}
