use std::fmt;
use std::path::Path;

use crate::store::StoreConfigError;

// A key file is one short line; anything longer is not one.
const MAX_SECRET_FILE_BYTES: u64 = 4096;
const MAX_SECRET_CHARS: usize = 256;

/// The access key that signs every request. The secret never prints.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    access_key_id: String,
    secret_key: String,
}

impl Credentials {
    pub fn new(access_key_id: &str, secret_key: &str) -> Result<Self, StoreConfigError> {
        let id = access_key_id.trim();
        if !(16..=128).contains(&id.len()) || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(StoreConfigError::AccessKeyId);
        }
        // Surrounding whitespace is dropped: a key file usually ends in a newline.
        let secret = secret_key.trim();
        let is_secret = !secret.is_empty()
            && secret.len() <= MAX_SECRET_CHARS
            && secret.chars().all(|c| c.is_ascii_graphic());
        if !is_secret {
            return Err(StoreConfigError::SecretKey);
        }
        Ok(Self {
            access_key_id: id.to_owned(),
            secret_key: secret.to_owned(),
        })
    }

    /// Reads the secret from a file, so it never passes through the environment.
    pub fn from_file(
        access_key_id: &str,
        secret_key_file: &Path,
    ) -> Result<Self, StoreConfigError> {
        let size = std::fs::metadata(secret_key_file)
            .map_err(|error| StoreConfigError::SecretFile(error.kind()))?
            .len();
        if size > MAX_SECRET_FILE_BYTES {
            return Err(StoreConfigError::SecretKey);
        }
        let secret = std::fs::read_to_string(secret_key_file)
            .map_err(|error| StoreConfigError::SecretFile(error.kind()))?;
        Self::new(access_key_id, &secret)
    }

    pub(crate) fn access_key_id(&self) -> &str {
        &self.access_key_id
    }

    pub(crate) fn expose_secret(&self) -> &str {
        &self.secret_key
    }
}

impl fmt::Debug for Credentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Credentials(redacted)")
    }
}
