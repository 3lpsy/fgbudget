//! The assistant's routes under `/api/v1/assistant`: the turn loop of `fgbudget-assistant`
//! bound to the tool layer (`fgbudget-tools`) and the caller's stored conversations.

mod about;
mod data;
mod journal;
mod list;
mod routes;
mod stream;
mod toolbox;
mod turn;

pub use routes::routes;
