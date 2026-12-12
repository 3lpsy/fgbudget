use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{Key, KeyInit, XChaCha20Poly1305, XNonce};

const KEY_BYTES: usize = 32;
const NONCE_BYTES: usize = 24;
const VERSION: &str = "v1:";
const MAX_SEALED_BYTES: usize = 8192;

/// Why a value could not be sealed or opened. Nothing of the key or the value is repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SealError {
    #[error("the sealing key must be 64 hexadecimal characters (32 random bytes)")]
    Key,
    #[error("no system randomness")]
    Random,
    #[error("the value is too large to seal")]
    TooLarge,
    /// The wrong key, another connection's value, or a changed one.
    #[error("the stored credential cannot be opened with this key")]
    Open,
}

/// The key for a sealed credential: XChaCha20-Poly1305, 32 bytes. Not printable.
#[derive(Clone)]
pub struct SealKey([u8; KEY_BYTES]);

impl fmt::Debug for SealKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SealKey(..)")
    }
}

impl SealKey {
    /// The key as its file holds it: 64 hexadecimal characters.
    pub fn from_hex(text: &str) -> Result<Self, SealError> {
        let mut key = [0_u8; KEY_BYTES];
        hex::decode_to_slice(text.trim(), &mut key).map_err(|_| SealError::Key)?;
        Ok(Self(key))
    }

    fn cipher(&self) -> XChaCha20Poly1305 {
        XChaCha20Poly1305::new(&Key::from(self.0))
    }

    /// Seals `secret` for one row. `bound_to` (the row and purpose) is authenticated with it,
    /// so a sealed value copied to another row does not open. A fresh random nonce each time.
    pub fn seal(&self, bound_to: &str, secret: &str) -> Result<String, SealError> {
        self.seal_bounded(bound_to, secret, MAX_SEALED_BYTES)
    }

    /// An explicit ciphertext size limit lets consumers bound their own stored credential type.
    pub fn seal_bounded(
        &self,
        bound_to: &str,
        secret: &str,
        max_encoded: usize,
    ) -> Result<String, SealError> {
        if secret.len() > max_encoded {
            return Err(SealError::TooLarge);
        }
        let mut nonce = [0_u8; NONCE_BYTES];
        getrandom::fill(&mut nonce).map_err(|_| SealError::Random)?;
        let payload = Payload {
            msg: secret.as_bytes(),
            aad: bound_to.as_bytes(),
        };
        let sealed = self
            .cipher()
            .encrypt(&XNonce::from(nonce), payload)
            .map_err(|_| SealError::TooLarge)?;
        let mut bytes = nonce.to_vec();
        bytes.extend_from_slice(&sealed);
        let text = format!("{VERSION}{}", STANDARD_NO_PAD.encode(bytes));
        if text.len() > max_encoded {
            return Err(SealError::TooLarge);
        }
        Ok(text)
    }

    pub fn open(&self, bound_to: &str, sealed: &str) -> Result<String, SealError> {
        let encoded = sealed.strip_prefix(VERSION).ok_or(SealError::Open)?;
        let bytes = STANDARD_NO_PAD
            .decode(encoded)
            .map_err(|_| SealError::Open)?;
        if bytes.len() <= NONCE_BYTES {
            return Err(SealError::Open);
        }
        let (nonce, sealed) = bytes.split_at(NONCE_BYTES);
        let nonce: [u8; NONCE_BYTES] = nonce.try_into().map_err(|_| SealError::Open)?;
        let payload = Payload {
            msg: sealed,
            aad: bound_to.as_bytes(),
        };
        let secret = self
            .cipher()
            .decrypt(&XNonce::from(nonce), payload)
            .map_err(|_| SealError::Open)?;
        String::from_utf8(secret).map_err(|_| SealError::Open)
    }
}
