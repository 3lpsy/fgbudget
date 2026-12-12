//! Upstream's client migration list, mirrored, so a budget file is at the version clients expect.

mod apply;
mod code;
mod error;
mod js;
mod list;
mod migration;
mod set;
#[cfg(test)]
mod tests;

pub use apply::{applied_migrations, create_default_database, migrate};
pub use error::MigrateError;
pub use list::{ADDITIVE_ONLY_CUTOFF, MIGRATIONS, RENAMED_MIGRATION};
pub use migration::{Change, Code, Migration};
pub use set::{MigrationSet, MigrationSetError, classify};
