//! `/more`: the phone's way to the pages that have no tab.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod page;

pub use page::MorePage;
