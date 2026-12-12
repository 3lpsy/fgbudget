use crate::QueryError;

/// The longest name a person types: a user name, a display name, a key's name.
pub const MAX_NAME_CHARS: usize = 255;
/// The most ids one request may name.
pub const MAX_IDS: usize = 1000;
const MAX_ID_BYTES: usize = 128;
const HASH_HEX_CHARS: usize = 64;

pub(crate) fn ensure(is_valid: bool, message: &'static str) -> Result<(), QueryError> {
    if is_valid {
        Ok(())
    } else {
        Err(QueryError::Invalid(message))
    }
}

/// A page asks for 1 to `PAGE_SIZE_CEILING` rows; the server's own maximum is checked before.
pub(crate) fn ensure_page_limit(limit: u32) -> Result<(), QueryError> {
    ensure(
        (1..=fgbudget_wire_meta::PAGE_SIZE_CEILING).contains(&limit),
        "limit must be 1 to 5000",
    )
}

/// Whether a value has the shape of an id: upstream's `^[a-zA-Z0-9_-]+$`, bounded. User ids
/// and the file ids clients choose are both UUIDs.
pub fn is_id(value: &str) -> bool {
    (1..=MAX_ID_BYTES).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Text a person typed or will read: bounded, not blank, no control characters.
pub(crate) fn is_label(value: &str, max: usize) -> bool {
    !value.trim().is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

/// A SHA-256 in lowercase hex, the form every stored secret takes.
pub(crate) fn is_hash(value: &str) -> bool {
    value.len() == HASH_HEX_CHARS
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// An identifier a machine minted: bounded printable ASCII without spaces.
pub(crate) fn is_token(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic())
}
