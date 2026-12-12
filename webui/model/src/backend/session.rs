use async_trait::async_trait;

use super::Outcome;
use crate::{Clock, Session, SignIn};

/// Who is here. A backend that answers `Unauthenticated` anywhere has forgotten its sign-in.
#[async_trait(?Send)]
pub trait SessionApi {
    /// The viewer's clock. Not an endpoint: an HTTP client reads the browser's.
    fn clock(&self) -> Clock;
    async fn session(&self) -> Outcome<Session>;
    async fn start_sign_in(&self) -> Outcome<SignIn>;
    async fn sign_out(&self) -> Outcome;
}
