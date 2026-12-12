use sha2::{Digest, Sha256};

/// How every key starts, so a credential can be told from a session token by its shape.
pub const API_KEY_PREFIX: &str = "fgb_";
const SECRET_BYTES: usize = 32;
/// How many of a key's hex digits are kept and shown, to tell keys apart.
const SHOWN_HEX: usize = 8;

/// A key fresh from the generator. Not `Debug`: `secret` is the key, handed to its user once
/// and stored nowhere.
pub struct MintedKey {
    pub secret: String,
    /// What is stored instead of the key.
    pub hash: String,
    /// The start of the key, kept to tell keys apart.
    pub prefix: String,
}

/// A new key: the prefix and 256 bits from the operating system's generator, as hex.
pub fn mint() -> Result<MintedKey, getrandom::Error> {
    let mut bytes = [0_u8; SECRET_BYTES];
    getrandom::fill(&mut bytes)?;
    let secret = format!("{API_KEY_PREFIX}{}", hex::encode(bytes));
    Ok(MintedKey {
        hash: hash(&secret),
        prefix: shown(&secret).to_owned(),
        secret,
    })
}

/// Whether a credential claims to be an API key. The shape grants nothing: it only decides that
/// the credential is judged as a key and as nothing else.
pub fn is_api_key(credential: &str) -> bool {
    credential.starts_with(API_KEY_PREFIX)
}

/// The part of a key that may be shown and logged.
pub(crate) fn shown(key: &str) -> &str {
    let end = (API_KEY_PREFIX.len() + SHOWN_HEX).min(key.len());
    key.get(..end).unwrap_or(API_KEY_PREFIX)
}

/// The hash a well-formed key is stored under; `None` for anything a mint could not have made.
pub(crate) fn hash_of(presented: &str) -> Option<String> {
    let digits = presented.strip_prefix(API_KEY_PREFIX)?;
    let is_minted_shape = digits.len() == SECRET_BYTES * 2
        && digits
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    is_minted_shape.then(|| hash(presented))
}

// A key is 256 random bits, so nothing can be guessed offline and a fast unsalted hash is enough.
fn hash(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}
