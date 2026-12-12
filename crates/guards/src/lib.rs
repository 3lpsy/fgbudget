//! Authorization: one check per question a handler may ask of an actor.

mod actor;
mod file;

#[cfg(test)]
mod tests;

pub use actor::{Denied, ensure_admin, ensure_session};
pub use file::{
    GuardError, ensure_file_administrator, ensure_file_reader, is_file_administrator,
    is_file_reader,
};
