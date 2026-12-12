use fgbudget_auth::{ClientAddressHeader, FailureLimiter, PublicUrl, Sessions};
use fgbudget_config::{TokenExpiration, UserCreationMode};
use fgbudget_oidc::OidcClient;

/// What signing in needs beyond the database.
pub struct SignIn {
    pub sessions: Sessions,
    pub user_creation_mode: UserCreationMode,
    /// Failed sign-in attempts per client address.
    pub limiter: FailureLimiter,
    /// Sign-in starts per client address, successful ones included.
    pub starts: FailureLimiter,
    /// `None`: no provider is configured and nobody can sign in.
    pub openid: Option<OpenIdSignIn>,
}

/// The provider and the origin its answers come back to.
pub struct OpenIdSignIn {
    pub public_url: PublicUrl,
    pub client: OidcClient,
}

/// The settings the state is built from, already validated. The default is a server nobody
/// can sign in to: no provider.
#[derive(Default)]
pub struct SignInSettings {
    pub token_expiration: TokenExpiration,
    pub user_creation_mode: UserCreationMode,
    pub client_address_header: Option<ClientAddressHeader>,
    pub openid: Option<OpenIdSignIn>,
    /// How many failed sign-ins an address may make, and in what window (`[auth]`).
    pub limiter: FailureLimiter,
}
