//! Amounts in minor units: formatting, parsing, the number pad and split arithmetic, in the
//! open budget's style.

mod format;
mod keypad;
mod parse;
mod split;
mod style;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use format::{MINUS, amount, figure, grouped, plain, rounded, signed, whole};
pub use keypad::{Key, Keypad};
pub use parse::{ParseError, flip_sign, parse};
pub use split::{is_balanced, remainder, spread};
pub use style::{Style, is_fractional, set_style, style, symbol};
