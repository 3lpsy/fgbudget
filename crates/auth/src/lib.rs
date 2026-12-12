//! Who a request acts for: sessions and their expiry, the sign-in under way, who may gain an
//! account, where a sign-in may return to, the rate limit on failures and the calls per key.

mod actor;
mod admission;
mod call_limiter;
mod client_address;
mod error;
mod limiter;
mod pending;
mod public_url;
mod sessions;
mod token;

#[cfg(test)]
mod tests;

pub use actor::{Actor, Via};
pub use admission::{Identity, admit};
pub use call_limiter::CallLimiter;
pub use client_address::{ClientAddressHeader, InvalidClientAddressHeader};
pub use error::AuthError;
pub use limiter::FailureLimiter;
pub use pending::{PENDING_SECONDS, PendingSignIn, begin_sign_in, take_sign_in};
pub use public_url::{InvalidPublicUrl, PublicUrl};
pub use sessions::{SessionRefusal, Sessions};
pub use token::{hash_secret, new_secret};
