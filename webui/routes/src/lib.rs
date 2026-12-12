//! The route table: every path of the app, the session gate around them and the shell.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod frame;
mod route;
mod screens;

pub use route::Route;
