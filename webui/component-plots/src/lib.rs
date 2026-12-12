//! The charts: spending stacked by category, the plan against what was spent, and a sparkline.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod chart;
mod plots;
mod trend;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use chart::stacked;
pub use plots::{PlanPlot, Sparkline, SpendingPlot};

pub use trend::TrendPlot;
