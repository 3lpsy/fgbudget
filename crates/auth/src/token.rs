use sha2::{Digest, Sha256};

use crate::AuthError;

const SECRET_BYTES: usize = 32;

/// 256 random bits as hex: a session token, an OpenID state or a PKCE verifier.
pub fn new_secret() -> Result<String, AuthError> {
    let mut bytes = [0_u8; SECRET_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| AuthError::Random)?;
    Ok(hex::encode(bytes))
}

/// What is stored instead of a secret. The secret is 256 random bits, so nothing can be guessed
/// offline and a fast unsalted hash is enough.
pub fn hash_secret(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}
