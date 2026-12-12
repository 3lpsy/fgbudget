use std::fmt;

const MAX_BYTES: usize = 128;

/// The id is not one a client could have chosen. The id itself is not repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a file id is 1 to 128 characters of A-Z, a-z, 0-9, _ and -")]
pub struct InvalidFileId;

/// A budget file's id, checked: upstream's `^[a-zA-Z0-9_-]+$`, bounded. It is the only thing
/// of a request that becomes a path component, and no value of this type holds a separator or
/// a dot, so no path built from one leaves the store.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileId(String);

impl FileId {
    pub fn parse(value: &str) -> Result<Self, InvalidFileId> {
        let is_valid = (1..=MAX_BYTES).contains(&value.len())
            && value
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
        if is_valid {
            Ok(Self(value.to_owned()))
        } else {
            Err(InvalidFileId)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FileId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
