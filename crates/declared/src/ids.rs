use sha2::{Digest, Sha256};

/// The file id of a declared budget: a UUID in the shape clients mint, derived from the key
/// alone, so a second run finds the budget the first one made.
pub fn file_id(key: &str) -> String {
    let digest = Sha256::digest(format!("fgbudget-declared:{key}").as_bytes());
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest.as_slice()[..16]);
    // Version 4 and the RFC variant, as in every id a client sends.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::file_id;

    #[test]
    fn a_key_always_gives_the_same_uuid_shaped_file_id() {
        let id = file_id("household");
        assert_eq!(id, file_id("household"));
        assert_ne!(id, file_id("household-2"));
        let parts: Vec<usize> = id.split('-').map(str::len).collect();
        assert_eq!(parts, [8, 4, 4, 4, 12]);
        assert_eq!(id.as_bytes()[14], b'4');
        assert!(id.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit()));
    }
}
