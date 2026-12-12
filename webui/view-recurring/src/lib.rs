//! `/recurring` and `/recurring/:id`: subscriptions and bills, what falls due, the series found
//! in the history that wait for a person, and one item with its price changes and charges.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod add;
mod breakdown;
mod charges;
mod decide;
mod detail;
mod draft;
mod edit;
mod fields;
mod head;
mod items;
mod menu;
mod page;
mod rows;
mod suggestions;
mod summary;
mod upcoming;
mod words;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

pub use detail::RecurringItemPage;
pub use page::RecurringPage;
