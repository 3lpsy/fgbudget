use fgbudget_tls_trust::TrustError;

/// Why a sign-in step failed. No variant carries the code, a token, the secret or a body.
#[derive(Debug, thiserror::Error)]
pub enum OidcError {
    /// The provider's own error code, such as `invalid_grant`.
    #[error("the provider refused the sign-in: {0}")]
    Refused(String),
    #[error("the provider answered with status {0}")]
    Status(u16),
    #[error("the provider could not be reached: {0}")]
    Transport(String),
    #[error("the provider's answer could not be read")]
    Decode,
    #[error("the provider names an endpoint that is neither https nor on loopback")]
    InsecureEndpoint,
    #[error("the answer came from another issuer than the configured provider")]
    IssuerMismatch,
    #[error("the provider did not answer with a bearer access token")]
    NotBearer,
    #[error("the access token lacks the required resource scope")]
    InsufficientScope,
    #[error("no identification was found")]
    NoIdentity,
    #[error("the HTTP client could not be built: {0}")]
    Build(String),
    #[error(transparent)]
    Trust(#[from] TrustError),
}
