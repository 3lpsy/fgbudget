//! What other pages show of received mail: a transaction's link to its message and its
//! details, inside the transaction sheet.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod details;

pub use details::TransactionMail;
