//! The icon set as inline SVG.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod glyph;
mod icon;

pub use glyph::{Brand, Glyph, IconSize};
pub use icon::Icon;
