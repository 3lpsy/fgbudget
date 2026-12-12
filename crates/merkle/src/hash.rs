use fgbudget_hlc::Timestamp;

use crate::murmur3::murmur3_32;

/// What a timestamp contributes to every trie node on its path: the hash of its canonical
/// string, unsigned as upstream's `Timestamp.hash()` returns it.
pub fn timestamp_hash(timestamp: &Timestamp) -> u32 {
    murmur3_32(timestamp.to_string().as_bytes(), 0)
}
