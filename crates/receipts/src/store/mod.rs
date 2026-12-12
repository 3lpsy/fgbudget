mod client;
mod config;
mod credentials;
mod error;
mod key;
mod listing;
mod request;
mod sigv4;
mod target;

pub use client::{Outcome, Store};
pub use config::{StoreConfig, StoreLimits};
pub use credentials::Credentials;
pub use error::{StoreConfigError, StoreError};
pub use listing::{Listing, ObjectRef};

#[cfg(test)]
mod tests;
