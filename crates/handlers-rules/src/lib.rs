//! Rules: what `/rules` answers, and what categories, payees and proposals read of them.

mod compose;
mod convert;
mod data;
pub mod delete;
mod enter;
pub mod list;
pub mod page;
pub mod post;
mod problems;
pub mod put;
mod retarget;
mod schedules;
mod words;
mod write;

pub use data::{listed_rule, payee_categories, stored_rules};
pub use retarget::retargeted;
pub use schedules::Schedules;
pub use write::prepare;

#[cfg(test)]
mod tests;
