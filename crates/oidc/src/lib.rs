//! The server as an OpenID Connect client: discovery, the authorization code flow with PKCE and
//! the UserInfo request.

mod claims;
mod client;
mod discovery;
mod error;
mod http;
mod pkce;
mod resource;
pub use resource::{ResourceGrant, resource_scopes};

#[cfg(test)]
mod tests;

pub use claims::UserInfo;
pub use client::{Grant, OidcClient, OidcSettings};
pub use error::OidcError;
pub use http::Timeouts;
pub use pkce::challenge;
