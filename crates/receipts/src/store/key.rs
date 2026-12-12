use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::store::{StoreConfigError, StoreError};

const MAX_KEY_BYTES: usize = 1024;
const MAX_PREFIX_BYTES: usize = 512;

/// SigV4's encoding: everything but the unreserved characters.
const STRICT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
const PATH: &AsciiSet = &STRICT.remove(b'/');

pub(crate) fn encode(value: &str) -> String {
    utf8_percent_encode(value, STRICT).to_string()
}

/// A key as a URL path: segments encoded, slashes kept.
pub(crate) fn encode_path(key: &str) -> String {
    utf8_percent_encode(key, PATH).to_string()
}

// A `.` or `..` segment would be rewritten by the URL parser after the path was signed.
fn is_plain(path: &str) -> bool {
    !path.chars().any(char::is_control)
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

/// Empty, or plain segments ending in one `/`.
pub(crate) fn ensure_prefix(prefix: &str) -> Result<(), StoreConfigError> {
    if prefix.is_empty() {
        return Ok(());
    }
    if prefix.len() > MAX_PREFIX_BYTES {
        return Err(StoreConfigError::Prefix("longer than 512 bytes"));
    }
    match prefix.strip_suffix('/') {
        Some(body) if is_plain(body) => Ok(()),
        Some(_) => Err(StoreConfigError::Prefix("not plain path segments")),
        None => Err(StoreConfigError::Prefix("does not end in `/`")),
    }
}

/// The key names one object under `prefix`: the only keys this crate may touch.
pub(crate) fn ensure_key(key: &str, prefix: &str) -> Result<(), StoreError> {
    let is_inside = key
        .strip_prefix(prefix)
        .is_some_and(|name| !name.is_empty());
    if is_inside && key.len() <= MAX_KEY_BYTES && is_plain(key) {
        Ok(())
    } else {
        Err(StoreError::Key)
    }
}

/// The last segment of a key: the message's name under any prefix.
pub(crate) fn file_name(key: &str) -> &str {
    key.rsplit('/').next().unwrap_or(key)
}
