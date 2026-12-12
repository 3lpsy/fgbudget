use std::fmt;

use base64::Engine;
use base64::alphabet::STANDARD;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use url::Url;

use crate::InputError;
use crate::https::ensure_https;

// A pasted token often loses its `=` padding.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// A setup token as the user pasted it: a base64 claim URL, good for one claim. It never
/// prints, because whoever claims it first gets the access URL.
#[derive(Clone, PartialEq, Eq)]
pub struct SetupToken {
    claim_url: Url,
}

impl SetupToken {
    /// Whitespace anywhere is dropped: tokens are pasted, sometimes wrapped over lines.
    pub fn parse(value: &str) -> Result<Self, InputError> {
        let compact: String = value.chars().filter(|c| !c.is_whitespace()).collect();
        let bytes = BASE64
            .decode(compact)
            .map_err(|_| InputError::TokenNotBase64)?;
        let text = String::from_utf8(bytes).map_err(|_| InputError::TokenNotAUrl)?;
        let claim_url = Url::parse(text.trim()).map_err(|_| InputError::TokenNotAUrl)?;
        ensure_https(&claim_url)?;
        if !claim_url.username().is_empty() || claim_url.password().is_some() {
            return Err(InputError::UnexpectedCredentials);
        }
        Ok(Self { claim_url })
    }

    pub(crate) fn claim_url(&self) -> &Url {
        &self.claim_url
    }
}

impl fmt::Debug for SetupToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SetupToken(redacted)")
    }
}
