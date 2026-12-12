//! The trust roots of this server's outbound TLS clients: a private CA file or the system store.

mod trust;

#[cfg(test)]
mod tests;

pub use trust::{CaFile, TrustError, client_config, ensure_ca_file, roots};
