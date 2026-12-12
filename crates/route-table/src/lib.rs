//! The shape of a route table: one `Route` per path and method, and the builder that adds them.

mod route;

pub use route::{Pace, Protocol, Route, Routes};
